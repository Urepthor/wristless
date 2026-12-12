//! The clock process: one small transparent window per clock, a tray icon, and a loop that wakes
//! once per second, fills in the face, and redraws only when the result actually changed.

use std::time::{Duration, Instant, SystemTime};

use tray_icon::TrayIconEvent;
use tray_icon::menu::MenuEvent;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowButtons, WindowId, WindowLevel};

use crate::config::{ClockCfg, Config, HourFormat, Hover, Mode, Paths, State, TimerDisplay, mtime};
use crate::face::{self, Face, Library};
use crate::platform::{self, Surface};
use crate::render::{self, Renderer};
use crate::timer::{self, Phase, Run};
use crate::{clock, menu, shortcut, sound, tray, update, util};
use resvg::tiny_skia::Pixmap;

pub enum UserEvent {
    Menu(MenuEvent),
    Tray(TrayIconEvent),
    /// Result of a background update check (errors are ignored: we just try again later).
    UpdateChecked(Result<update::Status, String>),
    /// Result of a background update install.
    UpdateInstalled(Result<update::Outcome, String>),
    /// The "show over everything" shortcut was pressed or released.
    Shortcut(global_hotkey::GlobalHotKeyEvent),
}

struct Widget {
    id: String,
    window: Window,
    surface: Surface,
    applied: ClockCfg,
    last_svg: String,
    last_scale: f32,
    needs_placement: bool,
    size: (u32, u32),
    fullscreen: Fullscreen,
    /// Burn-in protection: border width and where the clock sits inside it (all 0 when off).
    shift: (i32, i32, i32),
    /// The mouse is over the clock, as told by mouse events (used where the system can't be asked).
    hovered: bool,
    /// How opaque the clock is drawn right now (1 = solid; lower while faded by `hover`).
    opacity: f32,
    /// Clicks pass through because the clock is faded (`faded_click_through`).
    faded_through: bool,
    /// The last frame at full opacity, to fade without rendering the face again (only with `hover`).
    base: Option<Pixmap>,
    /// The filled-in timer badge last drawn (empty when there's none).
    last_badge: String,
    /// Pixels a badge above the clock takes, so the face stays put when it comes and goes.
    badge_top: i32,
    /// Clickable parts of the face and badge, in window pixels.
    buttons: Vec<render::Button>,
    /// Where the mouse is over the window (to know which button a click hits).
    cursor: (f32, f32),
    /// The mouse is over a button (the pointer shows a hand).
    over_button: bool,
}

/// An alarm that's ringing: how many more times its sound plays, and when next.
struct Ringing {
    clock: String,
    plays_left: u32,
    next: f64,
}

/// What a clock does while a fullscreen game, video or presentation covers its monitor.
#[derive(Clone, Copy, PartialEq)]
enum Fullscreen {
    /// No fullscreen app on this clock's monitor.
    No,
    /// Floating clock, hidden so it can't cover the game.
    Hidden,
    /// Floating clock the user wants to keep visible: clicks pass through it.
    PassThrough,
    /// Pinned clock behind the game: left completely alone, not even redrawn.
    Covered,
    /// The shortcut is showing it on top of everything, fullscreen apps included. Clicks pass
    /// through, so nothing can take focus away from a game.
    Peek,
}

struct App {
    paths: Paths,
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    state: State,
    state_dirty: Option<Instant>,
    lib: Library,
    faces_fp: u64,
    renderer: Renderer,
    widgets: Vec<Widget>,
    tray: tray::Tray,
    started: bool,
    monitors: Vec<[i32; 4]>,
    proxy: EventLoopProxy<UserEvent>,
    update: update::Status,
    update_busy: bool,
    update_checked: Option<Instant>,
    install_when_checked: bool,
    started_at: Instant,
    shortcut: shortcut::Shortcut,
    peek: shortcut::Peek,
    /// When the once-a-second tick is due.
    next_tick: Instant,
    /// When hover fading last ran (to animate at the same speed whatever the frame rate).
    last_hover: Instant,
    player: sound::Player,
    ringing: Vec<Ringing>,
}

pub fn run() {
    let paths = Paths::get();
    face::ensure_faces_dir(&paths.faces);

    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }
    let event_loop = builder.build().expect("could not start the event loop");
    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();
    let p = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| drop(p.send_event(UserEvent::Menu(e))))));
    let p = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |e| drop(p.send_event(UserEvent::Tray(e)))));
    let p = proxy.clone();
    global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(move |e| drop(p.send_event(UserEvent::Shortcut(e)))));

    let cfg = Config::load(&paths.settings).unwrap_or_else(|e| {
        eprintln!("{e}");
        Config::default()
    });
    if !paths.settings.exists() {
        let _ = cfg.save(&paths.settings);
    }
    let mut app = App {
        cfg_mtime: mtime(&paths.settings),
        state: State::load(&paths.state),
        state_dirty: None,
        lib: Library::load(&paths.faces),
        faces_fp: Library::fingerprint(&paths.faces),
        renderer: Renderer::new(),
        widgets: Vec::new(),
        tray: tray::Tray::new(),
        started: false,
        monitors: Vec::new(),
        proxy,
        update: update::Status::Unknown,
        update_busy: false,
        update_checked: None,
        install_when_checked: false,
        started_at: Instant::now(),
        shortcut: shortcut::Shortcut::new(),
        peek: shortcut::Peek::default(),
        next_tick: Instant::now(),
        last_hover: Instant::now(),
        player: sound::Player::default(),
        ringing: Vec::new(),
        cfg,
        paths,
    };
    util::apply_autostart(app.cfg.start_with_system);
    platform::register_app();
    update::clean_up_old_version();
    platform::sync_theme();
    let _ = event_loop.run_app(&mut app);
}

fn level(mode: Mode) -> WindowLevel {
    match mode {
        Mode::Floating => WindowLevel::AlwaysOnTop,
        Mode::Desktop => WindowLevel::AlwaysOnBottom,
    }
}

/// How long fading all the way in or out takes.
const FADE_TIME: Duration = Duration::from_millis(150);
/// How often to check where the mouse is while a clock fades on hover.
const HOVER_POLL: Duration = Duration::from_millis(100);
/// Animation frame interval.
const FRAME: Duration = Duration::from_millis(16);

fn next_second() -> Instant {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    Instant::now() + Duration::from_nanos(1_000_000_000 - now.subsec_nanos() as u64) + Duration::from_millis(3)
}

impl App {
    fn create_widget(&mut self, el: &ActiveEventLoop, c: &ClockCfg) {
        let mut attrs = Window::default_attributes()
            .with_title("Wristless")
            .with_decorations(false)
            .with_resizable(false)
            .with_enabled_buttons(WindowButtons::empty())
            .with_active(false)
            .with_window_level(level(c.mode));
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs = attrs.with_skip_taskbar(true);
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            attrs = attrs.with_x11_window_type(vec![WindowType::Utility]);
        }
        // Restore the saved position; keep_in_view() pulls it back on screen if monitors changed.
        let saved = self.state.positions.get(&c.id).copied();
        if let Some([x, y]) = saved {
            attrs = attrs.with_position(PhysicalPosition::new(x, y));
        }
        match platform::create_window(el, attrs) {
            Ok((window, surface)) => {
                let mut w = Widget {
                    id: c.id.clone(),
                    window,
                    surface,
                    applied: c.clone(),
                    last_svg: String::new(),
                    last_scale: 0.0,
                    needs_placement: saved.is_none(),
                    size: (0, 0),
                    fullscreen: Fullscreen::No,
                    shift: (0, 0, 0),
                    hovered: false,
                    opacity: 1.0,
                    faded_through: false,
                    base: None,
                    last_badge: String::new(),
                    badge_top: 0,
                    buttons: Vec::new(),
                    cursor: (-1.0, -1.0),
                    over_button: false,
                };
                Self::apply_window_flags(&mut w, c);
                self.widgets.push(w);
            }
            Err(e) => eprintln!("could not create a clock window: {e}"),
        }
    }

    /// Apply always-on-top / pinned and click-through. These go through the platform layer, which
    /// on Windows never activates the clock (so it can't steal focus from a game or anything else).
    fn apply_window_flags(w: &mut Widget, c: &ClockCfg) {
        let peek = w.fullscreen == Fullscreen::Peek;
        platform::set_level(&w.window, c.mode == Mode::Desktop && !peek);
        Self::apply_click_through(w, c);
        w.surface.after_window_change(&w.window);
    }

    /// Clicks pass through when the user asked for it, over fullscreen apps, and while faded if wanted.
    fn apply_click_through(w: &mut Widget, c: &ClockCfg) {
        let through = c.click_through || matches!(w.fullscreen, Fullscreen::Peek | Fullscreen::PassThrough) || w.faded_through;
        platform::set_click_through(&w.window, through);
        if through {
            w.hovered = false; // a click-through window gets no "mouse left" event
        }
    }

    /// Show a frame at the clock's current opacity.
    fn show(w: &mut Widget, mut pixmap: Pixmap, solid_hit: bool) {
        if w.opacity < 1.0 {
            render::fade(&mut pixmap, w.opacity);
        }
        w.surface.present(&w.window, pixmap, solid_hit);
    }

    /// Fade clocks in or out as the mouse comes and goes. Returns how soon to run again, if needed.
    fn hover(&mut self) -> Option<Duration> {
        let now = Instant::now();
        // Capped, so a fade that starts after a quiet second still animates from the beginning.
        let dt = now.duration_since(self.last_hover).min(FRAME * 2);
        self.last_hover = now;
        let mut next: Option<Duration> = None;
        for w in &mut self.widgets {
            let Some(c) = self.cfg.clock(&w.id) else { continue };
            if c.hover == Hover::None || matches!(w.fullscreen, Fullscreen::Hidden | Fullscreen::Covered) {
                continue;
            }
            let active = w.fullscreen == Fullscreen::No;
            let polled = if active { platform::cursor_over(&w.window) } else { None };
            let over = polled.unwrap_or(w.hovered);
            let faded = match (w.fullscreen, c.hover) {
                (Fullscreen::Peek, _) => false, // the shortcut is showing it: show it fully
                (_, Hover::FadeIn) => !(active && over),
                (_, Hover::FadeOut) => active && over && !(c.faded_click_through && platform::key_held(self.cfg.grab_key)),
                (_, Hover::None) => false,
            };
            // Only where the system tells where the mouse is: once clicks pass through, mouse events stop.
            let through = faded && active && c.faded_click_through && polled.is_some();
            if through != w.faded_through {
                w.faded_through = through;
                Self::apply_click_through(w, c);
            }
            let target = if faded { c.faded_opacity.clamp(0.05, 1.0) } else { 1.0 };
            let opacity = if c.fade_animation {
                let step = dt.as_secs_f32() / FADE_TIME.as_secs_f32();
                if w.opacity < target { (w.opacity + step).min(target) } else { (w.opacity - step).max(target) }
            } else {
                target
            };
            if opacity != w.opacity {
                w.opacity = opacity;
                if let Some(base) = w.base.clone() {
                    Self::show(w, base, !c.click_through);
                }
            }
            let wait = if w.opacity != target { FRAME } else { HOVER_POLL };
            next = Some(next.map_or(wait, |n| n.min(wait)));
        }
        next
    }

    /// Run hover fading now, and wake up for the next tick or animation frame, whichever comes first.
    fn schedule(&mut self, el: &ActiveEventLoop) {
        let wake = self.hover().map(|d| Instant::now() + d);
        el.set_control_flow(ControlFlow::WaitUntil(wake.map_or(self.next_tick, |t| t.min(self.next_tick))));
    }

    /// Make the windows match the settings: create, update or remove clocks.
    fn reconcile(&mut self, el: &ActiveEventLoop) {
        // Remember a removed clock, so the next one added gets its face and settings back.
        if let Some(gone) = self.widgets.iter().rev().find(|w| self.cfg.clock(&w.id).is_none()) {
            self.state.last_removed = Some(gone.applied.clone());
            self.state_dirty = Some(Instant::now());
        }
        self.widgets.retain(|w| self.cfg.clock(&w.id).is_some());
        for c in self.cfg.clocks.clone() {
            match self.widgets.iter_mut().find(|w| w.id == c.id) {
                Some(w) => {
                    let fading_changed = w.applied.hover != c.hover || w.applied.faded_click_through != c.faded_click_through;
                    if fading_changed {
                        // Start over solid; hover() fades it again if it should be.
                        w.opacity = 1.0;
                        w.faded_through = false;
                    }
                    if w.applied.mode != c.mode || w.applied.click_through != c.click_through || fading_changed {
                        Self::apply_window_flags(w, &c);
                    }
                    w.applied = c;
                    w.last_svg.clear();
                }
                None => self.create_widget(el, &c),
            }
        }
        self.refresh_tray();
        self.shortcut.set(&self.cfg.shortcut);
        let timer_keys: Vec<String> = self.cfg.timer_keys.iter().map(|k| k.keys.clone()).collect();
        self.shortcut.set_timer_keys(&timer_keys);
        if self.cfg.shortcut.trim().is_empty() {
            self.peek = shortcut::Peek::default();
        }
    }

    /// Re-check which clocks a fullscreen app covers (or the shortcut shows) and redraw.
    fn refresh_visibility(&mut self) -> Option<[i32; 4]> {
        let fullscreen = platform::fullscreen_monitor();
        self.update_fullscreen(fullscreen);
        for i in 0..self.widgets.len() {
            self.render(i);
        }
        fullscreen
    }

    fn render(&mut self, i: usize) {
        let w = &mut self.widgets[i];
        if matches!(w.fullscreen, Fullscreen::Hidden | Fullscreen::Covered) {
            return; // nobody can see it: don't spend any CPU while a game is running
        }
        let Some(c) = self.cfg.clock(&w.id) else { return };
        let face = self.lib.get(&c.face);
        let now = clock::now_in(&c.timezone);
        let mut tokens = clock::tokens(&now, c);
        // A timer is drawn by the face if it has a design for one, otherwise by the badge.
        let run = self.state.timers.get(&w.id).filter(|_| c.timer_display != TimerDisplay::Off);
        let in_face = run.is_some() && face.uses_timer && c.timer_display == TimerDisplay::Face;
        let blink = tokens.get("blink").is_some_and(|b| b == "1");
        if let (Some(r), true) = (run, in_face) {
            timer::tokens(r, timer::now(), blink, &mut tokens);
        }
        let mut svg = String::with_capacity(w.last_svg.capacity().max(1024));
        let filled = Renderer::fill(face, c, &tokens, &now, &mut svg);
        if let Err(e) = &filled {
            svg = format!("error: {e}"); // still lets "nothing changed" skip repeated renders
        }
        let mut badge = String::new();
        if let (Some(r), false) = (run, in_face) {
            let mut t = std::collections::HashMap::with_capacity(16);
            timer::tokens(r, timer::now(), blink, &mut t);
            let bc = ClockCfg { vars: badge_colors(face, c), ..c.clone() };
            if let Err(e) = Renderer::fill(&self.lib.badge, &bc, &t, &now, &mut badge) {
                badge = format!("error: {e}");
            }
        }
        let scale = c.scale.clamp(0.25, 4.0) * w.window.scale_factor() as f32;
        let shift = if self.cfg.burn_in_protection {
            let r = (3.0 * scale).round().clamp(2.0, 12.0) as i32;
            let minute = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs() / 60;
            let (dx, dy) = render::pixel_shift(minute, r);
            (r, dx, dy)
        } else {
            (0, 0, 0)
        };
        if svg == w.last_svg && badge == w.last_badge && scale == w.last_scale && shift == w.shift {
            return; // nothing visible changed: skip the render entirely
        }
        let (pixmap, mut buttons) = match (self.lib.error_for(&c.face), filled) {
            (Some(err), _) => (self.renderer.error_badge(&c.face, err, scale), vec![]),
            (None, Err(e)) => (self.renderer.error_badge(&face.id, &e, scale), vec![]),
            (None, Ok(())) => self
                .renderer
                .render_with_buttons(face, &svg, scale)
                .unwrap_or_else(|e| (self.renderer.error_badge(&face.id, &e, scale), vec![])),
        };
        let above = c.timer_display == TimerDisplay::BadgeAbove;
        let (pixmap, badge_top) = if badge.is_empty() {
            (pixmap, 0)
        } else {
            let (b, badge_buttons) = match badge.strip_prefix("error: ") {
                Some(e) => (self.renderer.error_badge(face::BADGE_ID, e, scale), vec![]),
                None => self
                    .renderer
                    .render_with_buttons(&self.lib.badge, &badge, scale)
                    .unwrap_or_else(|e| (self.renderer.error_badge(face::BADGE_ID, &e, scale), vec![])),
            };
            let (pixmap, face_top, (bx, by)) = render::stack(&pixmap, &b, above, (6.0 * scale).round() as u32);
            buttons = buttons.into_iter().map(|b| b.moved(0, face_top)).collect();
            buttons.extend(badge_buttons.into_iter().map(|b| b.moved(bx, by)));
            (pixmap, face_top)
        };
        // Burn-in protection draws the clock inside a border.
        w.buttons = buttons.into_iter().map(|b| b.moved(shift.0 + shift.1, shift.0 + shift.2)).collect();
        // A badge above the clock appearing or going: move the window so the face stays where it is.
        // (Not on the first draw: a saved position already includes it.)
        if badge_top != w.badge_top
            && w.size != (0, 0)
            && !w.needs_placement
            && let Ok(p) = w.window.outer_position()
        {
            w.window.set_outer_position(PhysicalPosition::new(p.x, p.y + w.badge_top - badge_top));
        }
        w.badge_top = badge_top;
        let pixmap = if shift.0 > 0 { render::with_border(&pixmap, shift.0, (shift.1, shift.2)) } else { pixmap };
        // Switching protection on or off grows or shrinks the border: keep the clock where it was.
        // (Not on the first draw: a saved position already includes the border.)
        if shift.0 != w.shift.0
            && w.size != (0, 0)
            && !w.needs_placement
            && let Ok(p) = w.window.outer_position()
        {
            let d = w.shift.0 - shift.0;
            w.window.set_outer_position(PhysicalPosition::new(p.x + d, p.y + d));
        }
        w.shift = shift;
        let (pw, ph) = (pixmap.width() as i32, pixmap.height() as i32);
        let size_changed = w.size != (pw as u32, ph as u32);
        w.size = (pw as u32, ph as u32);
        w.base = (c.hover != Hover::None).then(|| pixmap.clone());
        Self::show(w, pixmap, !c.click_through);
        w.last_svg = svg;
        w.last_badge = badge;
        w.last_scale = scale;
        if size_changed && !w.needs_placement {
            keep_in_view(&w.window, w.size);
        }
        if w.needs_placement {
            w.needs_placement = false;
            let index = i as i32;
            let w = &self.widgets[i];
            if let Some(m) = w.window.primary_monitor().or_else(|| w.window.current_monitor()) {
                let (p, s, f) = (m.position(), m.size(), m.scale_factor());
                let margin = (32.0 * f) as i32;
                let x = p.x + s.width as i32 - pw - margin;
                let y = p.y + margin + index * (ph + margin / 2);
                w.window.set_outer_position(PhysicalPosition::new(x, y));
            }
        }
    }

    fn tick(&mut self, el: &ActiveEventLoop) {
        // Settings changed on disk (Settings window, or a hand edit)?
        let mt = mtime(&self.paths.settings);
        if mt != self.cfg_mtime {
            self.cfg_mtime = mt;
            if let Ok(cfg) = Config::load(&self.paths.settings)
                && cfg != self.cfg
            {
                let autostart_changed = cfg.start_with_system != self.cfg.start_with_system;
                self.cfg = cfg;
                if autostart_changed {
                    util::apply_autostart(self.cfg.start_with_system);
                }
                self.reconcile(el);
            }
        }
        // Update check: about 30 s after starting, then once a day. "Update now" from Settings too.
        if self.paths.update_request.exists() {
            let _ = std::fs::remove_file(&self.paths.update_request);
            self.check_for_update(true);
        } else if self.cfg.check_for_updates
            && !self.update_busy
            && self.started_at.elapsed() > Duration::from_secs(30)
            && self.update_checked.is_none_or(|t| t.elapsed() > Duration::from_secs(24 * 3600))
        {
            self.check_for_update(false);
        }
        // "Bring back" requested from Settings or the command line?
        if self.paths.bring_back.exists() {
            let _ = std::fs::remove_file(&self.paths.bring_back);
            let ids: Vec<String> = self.widgets.iter().map(|w| w.id.clone()).collect();
            self.bring_to_center(el, &ids);
        }
        // A face was added or edited?
        let fp = Library::fingerprint(&self.paths.faces);
        if fp != self.faces_fp {
            self.faces_fp = fp;
            self.lib = Library::load(&self.paths.faces);
            self.widgets.iter_mut().for_each(|w| w.last_svg.clear());
            self.refresh_tray();
        }
        self.timers();
        // Get out of the way of fullscreen games (exclusive or borderless), videos and presentations.
        let fullscreen = self.refresh_visibility();
        if self.peek.active {
            // Stay above a game that keeps raising itself.
            self.widgets.iter().for_each(|w| platform::set_level(&w.window, false));
        }
        platform::sync_theme();
        if fullscreen.is_none() {
            // Window-stack upkeep and repositioning only happen when no fullscreen app is running: games
            // often change the screen resolution, and clocks must not move or reorder because of it.
            platform::maintain();
            // Monitors added, removed or rearranged: make sure every clock is still visible.
            let monitors = monitor_signature(el);
            if monitors != self.monitors {
                self.monitors = monitors;
                self.widgets.iter().for_each(|w| keep_in_view(&w.window, w.size));
            }
        }
        if self.state_dirty.is_some_and(|t| t.elapsed() > Duration::from_millis(800)) {
            // A drag just ended: pull the clock back if it was dropped partly off screen.
            if fullscreen.is_none() {
                self.widgets.iter().for_each(|w| keep_in_view(&w.window, w.size));
            }
            self.state_dirty = None;
            let _ = self.state.save(&self.paths.state);
        }
    }

    /// Decide, per clock, how to stay out of the way of a fullscreen app on its monitor.
    fn update_fullscreen(&mut self, fullscreen: Option<[i32; 4]>) {
        let hide = self.cfg.hide_when_fullscreen;
        let has_shortcut = !self.cfg.shortcut.trim().is_empty();
        let reveal = self.cfg.alarm.show_hidden_clocks;
        let ringing: Vec<&str> =
            self.state.timers.iter().filter(|(_, r)| reveal && r.phase() == Phase::Done).map(|(id, _)| id.as_str()).collect();
        for w in &mut self.widgets {
            let covered = fullscreen.is_some_and(|m| {
                let Ok(p) = w.window.outer_position() else { return false };
                let (cx, cy) = (p.x + w.size.0 as i32 / 2, p.y + w.size.1 as i32 / 2);
                cx >= m[0] && cy >= m[1] && cx < m[0] + m[2] && cy < m[1] + m[3]
            });
            let want = match (covered, w.applied.mode, hide) {
                _ if self.peek.active => Fullscreen::Peek,
                // Without a shortcut there'd be no way to see it, so it shows as usual.
                _ if w.applied.only_with_shortcut && has_shortcut && (covered || !ringing.contains(&w.id.as_str())) => Fullscreen::Hidden,
                (false, ..) => Fullscreen::No,
                (true, Mode::Desktop, _) => Fullscreen::Covered,
                (true, Mode::Floating, true) => Fullscreen::Hidden,
                (true, Mode::Floating, false) => Fullscreen::PassThrough,
            };
            if want == w.fullscreen {
                continue;
            }
            match std::mem::replace(&mut w.fullscreen, want) {
                Fullscreen::Hidden => platform::set_hidden(&w.window, false),
                Fullscreen::Peek => platform::set_level(&w.window, w.applied.mode == Mode::Desktop),
                _ => {}
            }
            match want {
                Fullscreen::Hidden => platform::set_hidden(&w.window, true),
                _ => {
                    if want == Fullscreen::Peek {
                        platform::set_level(&w.window, false); // on top of everything
                    }
                    w.faded_through = false; // no fading over fullscreen apps; hover() decides again after
                    let c = w.applied.clone();
                    Self::apply_click_through(w, &c);
                    w.surface.after_window_change(&w.window);
                    w.last_svg.clear(); // redraw now; it may have been paused
                }
            }
        }
    }

    /// Ask GitHub for the latest version in the background. With `then_install`, install it if newer.
    fn check_for_update(&mut self, then_install: bool) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_checked = Some(Instant::now());
        self.install_when_checked = then_install;
        let proxy = self.proxy.clone();
        std::thread::spawn(move || drop(proxy.send_event(UserEvent::UpdateChecked(update::check()))));
    }

    /// Download and install the available update in the background (or open the download page).
    fn install_update(&mut self) {
        let release = match &self.update {
            update::Status::Available(r) | update::Status::Failed(r, _) => r.clone(),
            _ => return,
        };
        self.update = update::Status::Installing(release.clone());
        self.update_busy = true;
        self.refresh_tray();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || drop(proxy.send_event(UserEvent::UpdateInstalled(update::install(&release)))));
    }

    /// Move clocks to the middle of the main display (a rescue for clocks that ended up out of reach).
    /// Several clocks are fanned out slightly so they don't hide each other.
    fn bring_to_center(&mut self, el: &ActiveEventLoop, ids: &[String]) {
        let Some(m) = el.primary_monitor().or_else(|| el.available_monitors().next()) else { return };
        let (p, s, f) = (m.position(), m.size(), m.scale_factor());
        let step = (36.0 * f) as i32;
        let n = ids.len() as i32;
        for (k, id) in ids.iter().enumerate() {
            let Some(w) = self.widgets.iter().find(|w| &w.id == id) else { continue };
            let (ww, wh) = (w.size.0 as i32, w.size.1 as i32);
            let offset = (k as i32 - (n - 1) / 2) * step;
            let x = p.x + (s.width as i32 - ww) / 2 + offset;
            let y = p.y + (s.height as i32 - wh) / 2 + offset;
            w.window.set_outer_position(PhysicalPosition::new(x, y));
            self.state.positions.insert(id.clone(), [x, y]);
        }
        self.state_dirty = Some(Instant::now());
    }

    fn refresh_tray(&mut self) {
        self.tray.set_menu(menu::tray_items(&self.cfg, &self.lib, &self.update, &self.state.timers));
    }

    /// Once a second: requests from other programs, timers that ran out, alarms that repeat or end.
    /// With no timers and no requests this is a single file-exists check.
    fn timers(&mut self) {
        for req in timer::take(&self.paths.timer_request) {
            self.timer_request(&req);
        }
        if self.state.timers.is_empty() {
            return;
        }
        let now = timer::now();
        let ids: Vec<String> = self.state.timers.keys().cloned().collect();
        for id in ids {
            let Some(run) = self.state.timers.get_mut(&id) else { continue };
            if run.ran_out(now) {
                if run.repeat {
                    run.restart(now);
                } else {
                    run.done_at = Some(run.anchor);
                }
                let run = run.clone();
                self.timers_changed();
                self.ring(&id, &run, now);
                self.event("done", &id, &run, now);
            } else if let Some(t) = run.done_at
                && self.cfg.alarm.flash_for > 0
                && now - t as f64 >= self.cfg.alarm.flash_for as f64
            {
                self.timer_action(&id, "dismiss", "", "");
            }
        }
        // Play ringing alarms again until they've played enough (or are dismissed).
        let every = self.cfg.alarm.every.max(1) as f64;
        let mut play = None;
        for r in &mut self.ringing {
            if r.plays_left > 0 && now >= r.next {
                if r.plays_left != u32::MAX {
                    r.plays_left -= 1;
                }
                r.next = now + every;
                play = Some(r.clock.clone());
            }
        }
        self.ringing.retain(|r| r.plays_left > 0);
        if let Some(id) = play
            && let Some(run) = self.state.timers.get(&id).cloned()
        {
            self.play_sound(&run);
        }
    }

    fn play_sound(&mut self, run: &Run) {
        let name = if run.sound.trim().is_empty() { self.cfg.alarm.sound.as_str() } else { run.sound.as_str() };
        if let Some(path) = sound::resolve(name, &self.paths.sounds) {
            self.player.play(&path, self.cfg.alarm.volume);
        }
    }

    /// A timer ran out: play its sound now and keep playing it as set under [alarm].
    fn ring(&mut self, id: &str, run: &Run, now: f64) {
        self.ringing.retain(|r| r.clock != id);
        self.play_sound(run);
        // "Until dismissed" doesn't apply to timers that restart by themselves: they'd never stop.
        let plays_left = match self.cfg.alarm.plays {
            0 if !run.repeat => u32::MAX,
            n => n.max(1) - 1,
        };
        if plays_left > 0 {
            self.ringing.push(Ringing { clock: id.to_string(), plays_left, next: now + self.cfg.alarm.every.max(1) as f64 });
        }
    }

    /// Tell the user's command about a timer event (start, pause, resume, add, done, stop).
    fn event(&self, name: &str, id: &str, run: &Run, now: f64) {
        timer::run_hook(&self.cfg.timer_command, name, id, run, now, &self.paths.timers_json);
    }

    /// Save timers (they survive restarts), update timers.json and the menus.
    fn timers_changed(&mut self) {
        let _ = self.state.save(&self.paths.state);
        // Only once timers have been used: nobody else needs an empty file.
        if !self.state.timers.is_empty() || self.paths.timers_json.exists() {
            let _ = std::fs::write(&self.paths.timers_json, timer::state_json(&self.state.timers, timer::now()));
        }
        self.refresh_tray();
    }

    /// Start, pause, resume, toggle, add to, restart or stop the timer on clock `id`.
    /// `what` names a timer from settings, its position in the list, or a duration (for start), or
    /// an amount of time (for add).
    fn timer_action(&mut self, id: &str, action: &str, what: &str, label: &str) {
        let now = timer::now();
        let current = self.state.timers.get(id).cloned();
        let action = match (action, current.as_ref().map(Run::phase)) {
            ("toggle", Some(Phase::Running)) => "pause",
            ("toggle", Some(Phase::Paused)) => "resume",
            ("toggle", Some(Phase::Done)) => "dismiss",
            ("toggle", None) => "stopwatch",
            (a, _) => a,
        };
        let (event, run) = match (action, current) {
            ("start", _) => {
                let preset = what.parse::<usize>().ok().and_then(|i| self.cfg.timers.get(i)).or_else(|| {
                    self.cfg.timers.iter().find(|p| !p.name.trim().is_empty() && p.name.trim().eq_ignore_ascii_case(what.trim()))
                });
                let (secs, name, sound, repeat) = match preset {
                    Some(p) => (timer::parse_duration(&p.duration), p.name.as_str(), p.sound.as_str(), p.repeat),
                    None => (timer::parse_duration(what), "", "", false),
                };
                let Some(secs) = secs else { return };
                let label = if label.trim().is_empty() { name } else { label };
                ("start", Run::timer(label, secs, sound, repeat, now))
            }
            ("stopwatch", _) => ("start", Run::stopwatch(label, now)),
            ("pause", Some(mut r)) if r.phase() == Phase::Running => {
                r.pause(now);
                ("pause", r)
            }
            ("resume", Some(mut r)) if r.phase() == Phase::Paused => {
                r.resume(now);
                ("resume", r)
            }
            ("add", Some(mut r)) if r.kind == timer::Kind::Timer && r.phase() != Phase::Done => {
                r.add(timer::parse_duration(what).unwrap_or(60));
                ("add", r)
            }
            ("restart", Some(mut r)) => {
                r.restart(now);
                ("start", r)
            }
            ("reset" | "dismiss" | "stop", Some(r)) => {
                self.state.timers.remove(id);
                self.ringing.retain(|x| x.clock != id);
                if self.ringing.is_empty() {
                    self.player.stop();
                }
                self.timers_changed();
                self.event("stop", id, &r, now);
                return;
            }
            _ => return,
        };
        if event == "start" {
            self.ringing.retain(|x| x.clock != id);
        }
        self.state.timers.insert(id.to_string(), run.clone());
        self.timers_changed();
        self.event(event, id, &run, now);
    }

    /// A request from `wristless --timer …` or Settings. Without a clock, it goes to the first
    /// clock (start) or the first clock with a timer (pause, resume…).
    fn timer_request(&mut self, req: &timer::Request) {
        let starts = matches!(req.cmd.as_str(), "start" | "stopwatch");
        let id = match self.cfg.clock(req.clock.trim()) {
            Some(c) => Some(c.id.clone()),
            None if starts => self.cfg.clocks.first().map(|c| c.id.clone()),
            None => {
                self.cfg.clocks.iter().find(|c| self.state.timers.contains_key(&c.id)).or(self.cfg.clocks.first()).map(|c| c.id.clone())
            }
        };
        if let Some(id) = id {
            self.timer_action(&id, &req.cmd, &req.what, &req.label);
        }
    }

    fn save_cfg(&mut self, el: &ActiveEventLoop) {
        let _ = self.cfg.save(&self.paths.settings);
        self.cfg_mtime = mtime(&self.paths.settings);
        self.reconcile(el);
        self.tick(el);
    }

    fn on_menu(&mut self, el: &ActiveEventLoop, id: &str) {
        let parts: Vec<&str> = id.split(':').collect();
        match parts.as_slice() {
            ["app", "quit"] => el.exit(),
            ["app", "settings"] => util::open_settings(self.cfg.clocks.first().map(|c| c.id.as_str())),
            ["app", "faces"] => util::open_path(&self.paths.faces.to_string_lossy()),
            ["app", "github"] => util::open_path("https://github.com/Urepthor/wristless"),
            ["app", "update"] => self.install_update(),
            ["app", "whatsnew"] => {
                if let update::Status::Available(r) | update::Status::Failed(r, _) = &self.update {
                    util::open_path(&r.page);
                }
            }
            ["app", "new"] => {
                let template = self.cfg.clocks.last().cloned().or_else(|| self.state.last_removed.clone());
                self.cfg.add_clock(template.as_ref());
                self.save_cfg(el);
            }
            ["app", "center"] => {
                let ids: Vec<String> = self.widgets.iter().map(|w| w.id.clone()).collect();
                self.bring_to_center(el, &ids);
            }
            ["app", "unlock"] => {
                self.cfg.clocks.iter_mut().for_each(|c| {
                    c.click_through = false;
                    c.locked = false;
                });
                self.save_cfg(el);
            }
            ["app", "burnin"] => {
                self.cfg.burn_in_protection = !self.cfg.burn_in_protection;
                self.save_cfg(el);
            }
            ["app", "autostart"] => {
                self.cfg.start_with_system = !self.cfg.start_with_system;
                util::apply_autostart(self.cfg.start_with_system);
                self.save_cfg(el);
            }
            ["clk", cid, action, rest @ ..] => {
                let cid = cid.to_string();
                if *action == "settings" {
                    return util::open_settings(Some(&cid));
                }
                if *action == "center" {
                    return self.bring_to_center(el, &[cid]);
                }
                if *action == "dup" {
                    let template = self.cfg.clock(&cid).cloned();
                    let new_id = self.cfg.add_clock(template.as_ref());
                    // Offset the copy so it doesn't sit exactly on top of the original.
                    if let Some([x, y]) = self.state.positions.get(&cid).copied() {
                        self.state.positions.insert(new_id, [x + 40, y + 40]);
                    }
                    return self.save_cfg(el);
                }
                if *action == "remove" {
                    self.cfg.clocks.retain(|c| c.id != cid);
                    return self.save_cfg(el);
                }
                if *action == "timer" {
                    let (what, arg) = (rest.first().copied().unwrap_or(""), rest.get(1).copied().unwrap_or(""));
                    if what == "edit" {
                        return util::open_settings_at(Some(&cid), "timers");
                    }
                    self.timer_action(&cid, what, arg, "");
                    self.refresh_visibility();
                    return;
                }
                let Some(c) = self.cfg.clock_mut(&cid) else { return };
                match (*action, rest) {
                    ("top", _) => c.mode = Mode::Floating,
                    ("desk", _) => c.mode = Mode::Desktop,
                    ("lock", _) => c.locked = !c.locked,
                    ("through", _) => c.click_through = !c.click_through,
                    ("hover", [m]) => {
                        c.hover = match *m {
                            "fade-out" => Hover::FadeOut,
                            "fade-in" => Hover::FadeIn,
                            _ => Hover::None,
                        }
                    }
                    ("fadethrough", _) => c.faded_click_through = !c.faded_click_through,
                    ("onlykey", _) => c.only_with_shortcut = !c.only_with_shortcut,
                    ("secs", _) => c.seconds = !c.seconds,
                    ("h12", _) => c.hour_format = if c.hour_format == HourFormat::H12 { HourFormat::H24 } else { HourFormat::H12 },
                    ("face", [f]) => c.face = f.to_string(),
                    ("size", [p]) => c.scale = p.parse::<f32>().unwrap_or(100.0) / 100.0,
                    _ => return,
                }
                self.save_cfg(el);
            }
            _ => {}
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            if Instant::now() >= self.next_tick {
                self.tick(el);
                self.next_tick = next_second();
            }
            self.schedule(el);
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.started {
            return;
        }
        self.started = true;
        self.reconcile(el);
        self.tick(el);
        self.next_tick = next_second();
        self.schedule(el);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Menu(e) => self.on_menu(el, &e.id.0),
            UserEvent::Tray(TrayIconEvent::DoubleClick { .. }) => util::open_settings(self.cfg.clocks.first().map(|c| c.id.as_str())),
            UserEvent::Tray(_) => {}
            UserEvent::Shortcut(e) => {
                if self.shortcut.is(e.id()) && self.peek.on(e.state(), self.cfg.shortcut_mode, Instant::now()) {
                    self.refresh_visibility();
                }
                if let Some(k) = self.shortcut.timer_key(e.id()).and_then(|i| self.cfg.timer_keys.get(i).cloned())
                    && e.state() == global_hotkey::HotKeyState::Pressed
                {
                    let req = timer::Request { cmd: k.action, what: k.what, label: String::new(), clock: k.clock };
                    self.timer_request(&req);
                    self.refresh_visibility();
                }
            }
            UserEvent::UpdateChecked(result) => {
                self.update_busy = false;
                let (status, install_now) = match result {
                    Ok(s) => (s, std::mem::take(&mut self.install_when_checked)),
                    Err(_) => (self.update.clone(), false), // offline or GitHub unreachable: stay quiet, retry tomorrow
                };
                if status != self.update {
                    self.update = status;
                    self.refresh_tray();
                }
                if install_now {
                    self.install_update();
                }
            }
            UserEvent::UpdateInstalled(result) => {
                let release = match &self.update {
                    update::Status::Installing(r) => r.clone(),
                    _ => return,
                };
                match result {
                    Ok(update::Outcome::Restarting) => el.exit(), // the new version is starting
                    Ok(update::Outcome::OpenedPage) => self.update = update::Status::Available(release),
                    Err(e) => self.update = update::Status::Failed(release, e),
                }
                self.update_busy = false;
                self.refresh_tray();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(i) = self.widgets.iter().position(|w| w.window.id() == id) else { return };
        let Some(c) = self.cfg.clock(&self.widgets[i].id).cloned() else { return };
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let w = &mut self.widgets[i];
                w.cursor = (position.x as f32, position.y as f32);
                if !w.buttons.is_empty() || w.over_button {
                    let over = w.buttons.iter().any(|b| b.contains(w.cursor.0, w.cursor.1));
                    if over != w.over_button {
                        w.over_button = over;
                        w.window.set_cursor(if over { winit::window::CursorIcon::Pointer } else { winit::window::CursorIcon::Default });
                    }
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                let (x, y) = self.widgets[i].cursor;
                if let Some(action) = self.widgets[i].buttons.iter().rev().find(|b| b.contains(x, y)).map(|b| b.action.clone()) {
                    // A button: "toggle", "start-Tea", "add-5m"…
                    let (cmd, what) = action.split_once('-').unwrap_or((action.as_str(), ""));
                    self.timer_action(&c.id, cmd, what, "");
                    self.refresh_visibility();
                } else if self.state.timers.get(&c.id).is_some_and(|r| r.phase() == Phase::Done) {
                    self.timer_action(&c.id, "dismiss", "", "");
                    self.refresh_visibility();
                } else if !c.locked {
                    let _ = self.widgets[i].window.drag_window();
                }
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Right, .. } => {
                let run = self.state.timers.get(&c.id);
                let m = menu::build(&menu::clock_items(&c, &self.cfg, &self.lib, Some(&self.update), run));
                platform::show_context_menu(&self.widgets[i].window, &m);
            }
            WindowEvent::CursorEntered { .. } | WindowEvent::CursorLeft { .. } => {
                self.widgets[i].hovered = matches!(event, WindowEvent::CursorEntered { .. });
                if c.hover != Hover::None {
                    self.schedule(el); // react now rather than at the next check
                }
            }
            WindowEvent::Moved(p) => {
                self.state.positions.insert(c.id.clone(), [p.x, p.y]);
                self.state_dirty = Some(Instant::now());
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.widgets[i].last_scale = 0.0;
                self.render(i);
            }
            WindowEvent::Resized(_) => {
                let w = &mut self.widgets[i];
                w.surface.resized(&w.window);
            }
            WindowEvent::RedrawRequested => {
                let w = &mut self.widgets[i];
                w.surface.redraw(&w.window);
            }
            _ => {}
        }
        let _ = el;
    }

    fn exiting(&mut self, _el: &ActiveEventLoop) {
        let _ = self.state.save(&self.paths.state);
    }
}

/// The timer badge takes the clock face's colours: its bg/fg/accent, or the closest it has
/// (Segment's LED colour, Vibes' paper and ink…).
fn badge_colors(face: &Face, c: &ClockCfg) -> std::collections::BTreeMap<String, String> {
    let v = face.var_values(&c.vars);
    let pick = |names: &[&str]| names.iter().find_map(|n| v.get(*n).filter(|x| x.starts_with('#')).cloned());
    let mut out = std::collections::BTreeMap::new();
    for (key, names) in [
        ("bg", &["bg", "card", "space", "paper", "dial", "bottom", "night_top"][..]),
        ("fg", &["fg", "ink", "led"][..]),
        ("accent", &["accent", "led", "on", "ink", "fg"][..]),
    ] {
        if let Some(colour) = pick(names) {
            out.insert(key.to_string(), colour);
        }
    }
    out
}

fn monitor_signature(el: &ActiveEventLoop) -> Vec<[i32; 4]> {
    el.available_monitors().map(|m| [m.position().x, m.position().y, m.size().width as i32, m.size().height as i32]).collect()
}

/// Move a clock fully onto the monitor it overlaps most (or the nearest one if it's entirely off
/// screen, e.g. after unplugging a monitor).
fn keep_in_view(window: &Window, size: (u32, u32)) {
    let Ok(pos) = window.outer_position() else { return };
    let (w, h) = (size.0 as i32, size.1 as i32);
    if w == 0 || h == 0 {
        return;
    }
    let mut monitors = platform::work_areas();
    if monitors.is_empty() {
        monitors =
            window.available_monitors().map(|m| [m.position().x, m.position().y, m.size().width as i32, m.size().height as i32]).collect();
    }
    let overlap = |m: &[i32; 4]| {
        let ox = (pos.x + w).min(m[0] + m[2]) - pos.x.max(m[0]);
        let oy = (pos.y + h).min(m[1] + m[3]) - pos.y.max(m[1]);
        ox.max(0) as i64 * oy.max(0) as i64
    };
    let distance = |m: &[i32; 4]| {
        let (dx, dy) = ((m[0] + m[2] / 2 - (pos.x + w / 2)) as i64, (m[1] + m[3] / 2 - (pos.y + h / 2)) as i64);
        dx * dx + dy * dy
    };
    let best = match monitors.iter().max_by_key(|m| overlap(m)) {
        Some(m) if overlap(m) > 0 => m,
        _ => match monitors.iter().min_by_key(|m| distance(m)) {
            Some(m) => m,
            None => return,
        },
    };
    let x = pos.x.min(best[0] + best[2] - w).max(best[0]);
    let y = pos.y.min(best[1] + best[3] - h).max(best[1]);
    if (x, y) != (pos.x, pos.y) {
        window.set_outer_position(PhysicalPosition::new(x, y));
    }
}
