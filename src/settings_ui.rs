//! The Settings window. It runs as its own short-lived process and talks to the clock only
//! through `settings.toml`: every change is saved immediately and the clock picks it up within a second.

use std::collections::HashMap;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Color32, RichText, TextureHandle, TextureOptions, vec2};

use crate::clock::{self, DATE_PRESETS};
use crate::config::{
    ClockCfg, Config, DEFAULT_SHORTCUT, GrabKey, HourFormat, Hover, Mode, Paths, Preset, ShortcutMode, Show, State, TIMER_KEY_ACTIONS,
    TimerDisplay, TimerKey, mtime,
};
use crate::face::{FACES_MD, Library, VarKind};
use crate::render::{self, Renderer};
use crate::{sound, timer, util};

const TIMEZONES: &[&str] = &[
    "UTC",
    "Europe/London",
    "Europe/Brussels",
    "Europe/Paris",
    "Europe/Berlin",
    "Europe/Madrid",
    "Europe/Moscow",
    "America/New_York",
    "America/Chicago",
    "America/Denver",
    "America/Los_Angeles",
    "America/Sao_Paulo",
    "Asia/Dubai",
    "Asia/Kolkata",
    "Asia/Singapore",
    "Asia/Shanghai",
    "Asia/Tokyo",
    "Australia/Sydney",
    "Pacific/Auckland",
];

/// Where a background "Check now" puts its answer (None while it's still checking).
type UpdateSlot = std::sync::Arc<std::sync::Mutex<Option<Result<crate::update::Status, String>>>>;

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Clock,
    Appearance,
    Face,
    Behaviour,
    Timers,
    About,
}

struct SettingsApp {
    paths: Paths,
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    load_error: Option<String>,
    lib: Library,
    faces_fp: u64,
    renderer: Renderer,
    selected: String,
    tab: Tab,
    thumbs: HashMap<String, Option<TextureHandle>>,
    preview: Option<(String, TextureHandle)>,
    last_poll: Instant,
    custom_date: bool,
    copied_at: Option<Instant>,
    copy_error: Option<String>,
    /// Result of "Check now": None while checking.
    update_check: Option<UpdateSlot>,
    update_requested: bool,
    /// Waiting for the user to press a new shortcut.
    recording_shortcut: bool,
    shortcut_error: Option<String>,
    /// Waiting for keys for this timer shortcut (its position in the list).
    recording_timer_key: Option<usize>,
    timer_key_error: Option<String>,
    /// Plays "Test" sounds.
    player: sound::Player,
}

pub fn run(paths: Paths, clock_id: Option<String>, tab: Option<String>) -> ExitCode {
    let (rgba, width, height) = render::icon_rgba(64);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Wristless Settings")
            .with_inner_size([680.0, 560.0])
            .with_min_inner_size([560.0, 460.0])
            .with_icon(egui::IconData { rgba, width, height }),
        ..Default::default()
    };
    let result =
        eframe::run_native("Wristless Settings", options, Box::new(move |cc| Ok(Box::new(SettingsApp::new(cc, paths, clock_id, tab)))));
    if result.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

impl SettingsApp {
    fn new(cc: &eframe::CreationContext<'_>, paths: Paths, clock_id: Option<String>, tab: Option<String>) -> Self {
        cc.egui_ctx.set_theme(egui::ThemePreference::System);
        cc.egui_ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 8.0);
            s.spacing.button_padding = vec2(10.0, 4.0);
        });
        let (cfg, load_error) = match Config::load(&paths.settings) {
            Ok(c) => (c, None),
            Err(e) => (Config::default(), Some(e)),
        };
        let selected =
            clock_id.filter(|id| cfg.clock(id).is_some()).or_else(|| cfg.clocks.first().map(|c| c.id.clone())).unwrap_or_default();
        let custom_date = cfg.clock(&selected).is_some_and(|c| c.date_format.contains('%'));
        SettingsApp {
            cfg_mtime: mtime(&paths.settings),
            lib: Library::load(&paths.faces),
            faces_fp: Library::fingerprint(&paths.faces),
            renderer: Renderer::new(),
            thumbs: HashMap::new(),
            preview: None,
            last_poll: Instant::now(),
            tab: match tab.as_deref() {
                Some("appearance") => Tab::Appearance,
                Some("face") => Tab::Face,
                Some("behaviour") => Tab::Behaviour,
                Some("timers") => Tab::Timers,
                Some("about") => Tab::About,
                _ => Tab::Clock,
            },
            copied_at: None,
            copy_error: None,
            update_check: None,
            update_requested: false,
            recording_shortcut: false,
            shortcut_error: None,
            recording_timer_key: None,
            timer_key_error: None,
            player: sound::Player::default(),
            custom_date,
            load_error,
            selected,
            cfg,
            paths,
        }
    }

    fn poll_disk(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_poll = Instant::now();
        let mt = mtime(&self.paths.settings);
        if mt != self.cfg_mtime {
            self.cfg_mtime = mt;
            match Config::load(&self.paths.settings) {
                Ok(c) => {
                    self.cfg = c;
                    self.load_error = None;
                }
                Err(e) => self.load_error = Some(e),
            }
        }
        let fp = Library::fingerprint(&self.paths.faces);
        if fp != self.faces_fp {
            self.faces_fp = fp;
            self.lib = Library::load(&self.paths.faces);
            self.thumbs.clear();
            self.preview = None;
        }
    }

    fn save(&mut self) {
        if self.load_error.is_some() {
            return; // never overwrite a file the user is fixing by hand
        }
        let _ = self.cfg.save(&self.paths.settings);
        self.cfg_mtime = mtime(&self.paths.settings);
    }

    fn texture(ctx: &egui::Context, name: &str, px: &resvg::tiny_skia::Pixmap) -> TextureHandle {
        let img = egui::ColorImage::from_rgba_premultiplied([px.width() as usize, px.height() as usize], px.data());
        ctx.load_texture(name, img, TextureOptions::LINEAR)
    }

    /// Render a face for this clock, scaled to fit `max` (in points).
    fn render_fit(&mut self, c: &ClockCfg, face_id: &str, max: egui::Vec2, ppp: f32) -> Option<(String, resvg::tiny_skia::Pixmap)> {
        let face = self.lib.get(face_id).clone();
        let now = clock::now_in(&c.timezone);
        let tokens = clock::tokens(&now, c);
        let mut svg = String::new();
        Renderer::fill(&face, c, &tokens, &now, &mut svg).ok()?;
        let base = self.renderer.render(&face, &svg, 1.0).ok()?;
        let fit = (max.x / base.width() as f32).min(max.y / base.height() as f32).min(1.6);
        let px = self.renderer.render(&face, &svg, fit * ppp).ok()?;
        Some((svg, px))
    }

    fn preview_ui(&mut self, ui: &mut egui::Ui) {
        let Some(c) = self.cfg.clock(&self.selected).cloned() else { return };
        let ppp = ui.ctx().pixels_per_point();
        let max = vec2(ui.available_width().min(420.0), 110.0);
        let key = format!("{}|{}", c.face, ui.available_width() as u32);
        if let Some((svg, px)) = self.render_fit(&c, &c.face, max, ppp) {
            let stale = self.preview.as_ref().is_none_or(|(s, _)| *s != format!("{key}{svg}"));
            if stale {
                let tex = Self::texture(ui.ctx(), "preview", &px);
                self.preview = Some((format!("{key}{svg}"), tex));
            }
        }
        egui::Frame::new().fill(Color32::from_rgb(0x22, 0x2a, 0x44)).corner_radius(10.0).inner_margin(12.0).show(ui, |ui| {
            ui.set_min_height(118.0);
            ui.vertical_centered(|ui| match &self.preview {
                Some((_, tex)) => {
                    let size = tex.size_vec2() / ppp;
                    ui.add_space(((110.0 - size.y) / 2.0).max(0.0));
                    ui.image((tex.id(), size));
                }
                None => {
                    ui.colored_label(Color32::LIGHT_RED, "This face could not be drawn. See the Watch face tab.");
                }
            });
        });
    }

    fn clock_tab(c: &mut ClockCfg, custom_date: &mut bool, ui: &mut egui::Ui) {
        egui::Grid::new("clock").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
            ui.label("Show");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut c.show, Show::Both, "Time + date");
                ui.selectable_value(&mut c.show, Show::Time, "Time");
                ui.selectable_value(&mut c.show, Show::Date, "Date");
            });
            ui.end_row();

            ui.label("Time format");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut c.hour_format, HourFormat::H24, "24-hour");
                ui.selectable_value(&mut c.hour_format, HourFormat::H12, "12-hour");
            });
            ui.end_row();

            ui.label("Seconds");
            ui.checkbox(&mut c.seconds, "Show seconds");
            ui.end_row();

            ui.label("Date format");
            ui.vertical(|ui| {
                let current = if *custom_date {
                    "Custom…"
                } else {
                    DATE_PRESETS.iter().find(|(k, _)| *k == c.date_format).map_or(DATE_PRESETS[0].1, |(_, v)| *v)
                };
                egui::ComboBox::from_id_salt("datefmt").selected_text(current).width(220.0).show_ui(ui, |ui| {
                    for (key, example) in DATE_PRESETS {
                        if ui.selectable_label(!*custom_date && c.date_format == *key, *example).clicked() {
                            c.date_format = key.to_string();
                            *custom_date = false;
                        }
                    }
                    if ui.selectable_label(*custom_date, "Custom…").clicked() {
                        *custom_date = true;
                        if !c.date_format.contains('%') {
                            c.date_format = "%A %e %B".into();
                        }
                    }
                });
                if *custom_date {
                    ui.add(egui::TextEdit::singleline(&mut c.date_format).desired_width(220.0));
                    ui.hyperlink_to(
                        "Format codes (%A = weekday, %e = day, %B = month…)",
                        "https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html",
                    );
                }
            });
            ui.end_row();

            ui.label("Time zone");
            ui.vertical(|ui| {
                let shown = if c.timezone.is_empty() { "System (local)".to_string() } else { c.timezone.clone() };
                egui::ComboBox::from_id_salt("tz").selected_text(shown).width(220.0).height(320.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut c.timezone, String::new(), "System (local)");
                    for tz in TIMEZONES {
                        ui.selectable_value(&mut c.timezone, tz.to_string(), *tz);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("or type one:");
                    ui.add(egui::TextEdit::singleline(&mut c.timezone).hint_text("e.g. America/Toronto").desired_width(150.0));
                });
                if !c.timezone.trim().is_empty() && jiff::tz::TimeZone::get(c.timezone.trim()).is_err() {
                    ui.colored_label(Color32::LIGHT_RED, "Unknown time zone. Use a name like Europe/Brussels.");
                }
            });
            ui.end_row();

            ui.label("Label");
            ui.add(egui::TextEdit::singleline(&mut c.label).hint_text("e.g. Tokyo (optional)").desired_width(220.0));
            ui.end_row();
        });
    }

    fn appearance_tab(&mut self, ui: &mut egui::Ui) {
        let face = self.lib.get(&self.cfg.clock(&self.selected).map(|c| c.face.clone()).unwrap_or_default()).clone();
        let Some(c) = self.cfg.clock_mut(&self.selected) else { return };
        egui::Grid::new("look").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
            ui.label("Size");
            let mut pct = c.scale * 100.0;
            if ui.add(egui::Slider::new(&mut pct, 25.0..=300.0).suffix("%").step_by(5.0)).changed() {
                c.scale = pct / 100.0;
            }
            ui.end_row();

            if face.template.uses("bg_opacity") {
                ui.label("Background");
                let mut pct = c.background_opacity * 100.0;
                if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("% opaque").step_by(5.0)).changed() {
                    c.background_opacity = pct / 100.0;
                }
                ui.end_row();
            }

            for v in &face.vars {
                ui.label(&v.label);
                let mut value = c.vars.get(&v.key).cloned().unwrap_or_else(|| v.default.clone());
                let changed = match &v.kind {
                    VarKind::Color => {
                        let mut col = Color32::from_hex(&value).unwrap_or(Color32::WHITE);
                        let r = egui::color_picker::color_edit_button_srgba(ui, &mut col, egui::color_picker::Alpha::Opaque);
                        if r.changed() {
                            value = col.to_hex()[..7].to_string();
                        }
                        r.changed()
                    }
                    VarKind::Number { min, max } => {
                        let mut n: f64 = value.parse().unwrap_or(*min);
                        let r = ui.add(egui::Slider::new(&mut n, *min..=*max));
                        if r.changed() {
                            value = crate::template::fmt_num(n);
                        }
                        r.changed()
                    }
                    VarKind::Text => ui.add(egui::TextEdit::singleline(&mut value).desired_width(220.0)).changed(),
                };
                if changed {
                    c.vars.insert(v.key.clone(), value);
                }
                ui.end_row();
            }
        });
        if !face.vars.is_empty() && ui.button("Reset colours to the face's defaults").clicked() {
            c.vars.clear();
        }
    }

    fn face_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Open faces folder").clicked() {
                util::open_path(&self.paths.faces.to_string_lossy());
            }
            if ui
                .button("Copy AI prompt")
                .on_hover_text("Copies a ready-made prompt, including the face format guide, to paste into any AI chat")
                .clicked()
            {
                ui.ctx().copy_text(ai_prompt());
                self.copied_at = Some(Instant::now());
            }
            if self.copied_at.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                ui.colored_label(Color32::from_rgb(0x5f, 0xd3, 0x9a), "Copied! Paste it into ChatGPT, Claude or Gemini.");
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Make an editable copy")
                .on_hover_text("Copies the selected face into your faces folder so you can change it by hand")
                .clicked()
                && let Some(c) = self.cfg.clock(&self.selected)
            {
                let face = self.lib.get(&c.face).clone();
                match crate::face::make_editable_copy(&face, &self.paths.faces) {
                    Ok(id) => {
                        util::open_path(&self.paths.faces.join(&id).to_string_lossy());
                        if let Some(c) = self.cfg.clock_mut(&self.selected) {
                            c.face = id;
                        }
                        self.last_poll = Instant::now() - Duration::from_secs(1); // pick up the new folder now
                    }
                    Err(e) => self.copy_error = Some(format!("Could not copy the face: {e}")),
                }
            }
            if ui.button("How to make faces by hand").clicked() {
                util::open_path(&self.paths.faces.join("HOW-TO-MAKE-FACES.md").to_string_lossy());
            }
        });
        if let Some(err) = &self.copy_error {
            ui.colored_label(Color32::LIGHT_RED, err);
        }
        ui.label(
            RichText::new(
                "With AI: copy the AI prompt, describe the look you want, then save the two files the AI gives you \
                 (face.toml and face.svg) in a new folder inside the faces folder. By hand: make an editable copy of a \
                 face and change its face.svg in any text editor. Changes appear right away.",
            )
            .weak(),
        );
        for (name, err) in &self.lib.errors {
            ui.colored_label(Color32::LIGHT_RED, format!("Problem in {name}: {err}"));
        }
        ui.add_space(6.0);
        let Some(c) = self.cfg.clock(&self.selected).cloned() else { return };
        let ppp = ui.ctx().pixels_per_point();
        let ids: Vec<(String, String)> = self.lib.faces.iter().map(|f| (f.id.clone(), f.name.clone())).collect();
        let cell = vec2(150.0, 112.0);
        let cols = ((ui.available_width() + 8.0) / (cell.x + 8.0)).floor().max(1.0) as usize;
        let descriptions: HashMap<String, String> = self
            .lib
            .faces
            .iter()
            .map(|f| {
                (
                    f.id.clone(),
                    [f.description.as_str(), &format!("by {}", f.author)]
                        .iter()
                        .filter(|s| !s.is_empty() && **s != "by ")
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            })
            .collect();
        let mut chosen = None;
        egui::Grid::new("faces").spacing([8.0, 8.0]).show(ui, |ui| {
            for (n, (id, name)) in ids.iter().enumerate() {
                if n > 0 && n % cols == 0 {
                    ui.end_row();
                }
                if !self.thumbs.contains_key(id) {
                    let mut thumb_cfg = c.clone();
                    thumb_cfg.vars.clear();
                    let tex = self.render_fit(&thumb_cfg, id, vec2(134.0, 72.0), ppp).map(|(_, px)| Self::texture(ui.ctx(), id, &px));
                    self.thumbs.insert(id.clone(), tex);
                }
                let selected = *id == c.face;
                let stroke = if selected {
                    egui::Stroke::new(2.0, ui.visuals().selection.bg_fill)
                } else {
                    egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color)
                };
                let resp = egui::Frame::new()
                    .stroke(stroke)
                    .corner_radius(8.0)
                    .fill(Color32::from_rgb(0x22, 0x2a, 0x44))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_min_size(cell - vec2(16.0, 16.0));
                        ui.set_max_size(cell - vec2(16.0, 16.0));
                        ui.vertical_centered(|ui| {
                            match self.thumbs.get(id).and_then(|t| t.as_ref()) {
                                Some(tex) => {
                                    let size = tex.size_vec2() / ppp;
                                    ui.add_space(((72.0 - size.y) / 2.0).max(0.0));
                                    ui.image((tex.id(), size));
                                    ui.add_space(((72.0 - size.y) / 2.0).max(0.0));
                                }
                                None => {
                                    ui.add_space(26.0);
                                    ui.colored_label(Color32::LIGHT_RED, "error");
                                    ui.add_space(26.0);
                                }
                            }
                            ui.label(RichText::new(name).color(Color32::WHITE));
                        });
                    })
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_text(descriptions.get(id).cloned().unwrap_or_default());
                if resp.clicked() {
                    chosen = Some(id.clone());
                }
            }
        });
        if let (Some(id), Some(c)) = (chosen, self.cfg.clock_mut(&self.selected)) {
            c.face = id;
        }
    }

    fn behaviour_tab(&mut self, ui: &mut egui::Ui) {
        let shortcut = self.cfg.shortcut.trim().to_string();
        let grab = self.cfg.grab_key.label();
        if let Some(c) = self.cfg.clock_mut(&self.selected) {
            ui.heading("This clock");
            ui.horizontal(|ui| {
                ui.radio_value(&mut c.mode, Mode::Floating, "Floating (always on top)");
                ui.radio_value(&mut c.mode, Mode::Desktop, "Pinned to the desktop");
            });
            ui.checkbox(&mut c.locked, "Lock position (can't be dragged)");
            ui.checkbox(&mut c.click_through, "Click-through (clicks go to whatever is underneath)");
            if c.click_through {
                ui.label(RichText::new("Tip: to undo click-through later, use the Wristless icon in the tray / menu bar.").weak());
            }
            ui.horizontal(|ui| {
                ui.label("When the mouse is over it:");
                ui.radio_value(&mut c.hover, Hover::None, "Nothing");
                ui.radio_value(&mut c.hover, Hover::FadeOut, "Fade out")
                    .on_hover_text("The clock turns see-through while the mouse is over it, so you can see what's behind it");
                ui.radio_value(&mut c.hover, Hover::FadeIn, "Fade in").on_hover_text("The clock stays faded until the mouse is over it");
            });
            if c.hover != Hover::None {
                ui.indent("fade", |ui| {
                    let mut pct = c.faded_opacity * 100.0;
                    if ui.add(egui::Slider::new(&mut pct, 5.0..=90.0).suffix("% opaque when faded").step_by(5.0)).changed() {
                        c.faded_opacity = pct / 100.0;
                    }
                    ui.checkbox(&mut c.faded_click_through, format!("Clicks go through while faded (hold {grab} to grab it)")).on_hover_text(
                        "While the clock is faded, clicks reach whatever is underneath. Hold the key to make it solid again, to drag it or right-click it.",
                    );
                    ui.checkbox(&mut c.fade_animation, "Fade smoothly");
                });
            }
            let label = if shortcut.is_empty() {
                "Only show when I press the shortcut (set a shortcut below first)".to_string()
            } else {
                format!("Only show when I press the shortcut ({shortcut})")
            };
            ui.checkbox(&mut c.only_with_shortcut, label).on_hover_text(
                "Keeps this clock out of sight, which also spares OLED screens. Press the shortcut to show it on top of everything,                  then tap again or let go to hide it. While it's hidden, reach Wristless from its icon in the tray / menu bar.",
            );
        }
        ui.add_space(12.0);
        ui.heading("All clocks");
        if ui
            .button("Bring all clocks back to the center of the screen")
            .on_hover_text("Use this if a clock ended up somewhere you can't reach")
            .clicked()
        {
            let _ = std::fs::write(&self.paths.bring_back, "");
        }
        ui.checkbox(&mut self.cfg.start_with_system, "Start Wristless when I log in");
        ui.checkbox(&mut self.cfg.hide_when_fullscreen, "Hide floating clocks during fullscreen games, videos and presentations")
            .on_hover_text("Works for exclusive and borderless fullscreen. When this is off, clocks stay visible but clicks pass through them, so they never get in the way of a game.");
        ui.checkbox(&mut self.cfg.burn_in_protection, "Burn-in protection for OLED screens")
            .on_hover_text("Moves every clock by one pixel each minute, a few pixels at most, the way OLED TVs and always-on watch screens do. You won't notice it, but no edge of the clock stays on the same pixels for long. A darker face and a lower background opacity help too.");
        ui.horizontal(|ui| {
            ui.label("Key that grabs a faded clock that lets clicks through:");
            for key in [GrabKey::Ctrl, GrabKey::Shift, GrabKey::Alt] {
                ui.radio_value(&mut self.cfg.grab_key, key, key.label());
            }
        });
        ui.add_space(12.0);
        self.shortcut_ui(ui);
    }

    fn shortcut_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Shortcut");
        ui.label("Show every clock on top of everything, even over fullscreen and borderless games. Clicks pass through, so your game keeps focus.");
        if self.recording_shortcut
            && let Some(result) = ui.input(|i| recorded_shortcut(&i.events))
        {
            self.recording_shortcut = false;
            self.shortcut_error = None;
            match result {
                Ok(text) if text == self.cfg.shortcut => {}
                Ok(text) => match crate::shortcut::check_available(&text) {
                    Ok(()) => self.cfg.shortcut = text,
                    Err(e) => self.shortcut_error = Some(e),
                },
                Err(Some(e)) => self.shortcut_error = Some(e),
                Err(None) => {} // cancelled
            }
        }
        ui.horizontal_wrapped(|ui| {
            let current = if self.cfg.shortcut.trim().is_empty() { "Off".to_string() } else { self.cfg.shortcut.clone() };
            ui.label(RichText::new(current).strong().monospace());
            if self.recording_shortcut {
                ui.label(RichText::new("Press the new shortcut… (Esc to cancel)").color(Color32::from_rgb(0xff, 0xb0, 0x40)));
                ui.ctx().request_repaint();
            } else if ui.button("Change…").clicked() {
                self.recording_shortcut = true;
                self.shortcut_error = None;
            }
            if !self.cfg.shortcut.is_empty() && !self.recording_shortcut && ui.button("Turn off").clicked() {
                self.cfg.shortcut.clear();
            }
            if self.cfg.shortcut != DEFAULT_SHORTCUT && !self.recording_shortcut && ui.button(format!("Use {DEFAULT_SHORTCUT}")).clicked() {
                self.shortcut_error = crate::shortcut::check_available(DEFAULT_SHORTCUT).err();
                if self.shortcut_error.is_none() {
                    self.cfg.shortcut = DEFAULT_SHORTCUT.into();
                }
            }
        });
        if let Some(e) = &self.shortcut_error {
            ui.colored_label(Color32::LIGHT_RED, e);
        }
        ui.add_enabled_ui(!self.cfg.shortcut.is_empty(), |ui| {
            ui.radio_value(&mut self.cfg.shortcut_mode, ShortcutMode::TapOrHold, "Tap to switch on or off, or hold to show while held");
            ui.radio_value(&mut self.cfg.shortcut_mode, ShortcutMode::Toggle, "Tap to switch on or off");
            ui.radio_value(&mut self.cfg.shortcut_mode, ShortcutMode::Hold, "Show only while held");
        });
    }

    /// Ask the running clock to do something with a timer (it picks it up within a second).
    fn timer_request(&self, cmd: &str, what: &str) {
        let req = timer::Request { cmd: cmd.into(), what: what.into(), clock: self.selected.clone(), ..timer::Request::default() };
        let _ = timer::send(&self.paths.timer_request, &req);
    }

    fn timers_tab(&mut self, ui: &mut egui::Ui) {
        let sounds = sound::choices(&self.paths.sounds);
        let face_draws = self.cfg.clock(&self.selected).is_some_and(|c| self.lib.get(&c.face).uses_timer);
        if let Some(c) = self.cfg.clock_mut(&self.selected) {
            ui.heading("This clock");
            ui.horizontal_wrapped(|ui| {
                ui.label("Show timers and stopwatches:");
                ui.radio_value(&mut c.timer_display, TimerDisplay::Face, "In the face")
                    .on_hover_text("Faces with a timer design of their own draw it themselves; other faces get the badge");
                ui.radio_value(&mut c.timer_display, TimerDisplay::Badge, "Badge under the clock");
                ui.radio_value(&mut c.timer_display, TimerDisplay::BadgeAbove, "Badge above it");
                ui.radio_value(&mut c.timer_display, TimerDisplay::Off, "Don't show").on_hover_text("It still rings when it runs out");
            });
            if c.timer_display == TimerDisplay::Face && !face_draws {
                ui.label(RichText::new("This face has no timer design of its own, so it uses the badge.").weak());
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Start a stopwatch").clicked() {
                self.timer_request("stopwatch", "");
            }
            if ui.button("Pause / resume").clicked() {
                self.timer_request("toggle", "");
            }
            if ui.button("Stop").on_hover_text("Cancels the timer or stopwatch on this clock, or dismisses one that rings").clicked() {
                self.timer_request("reset", "");
            }
        });

        ui.add_space(10.0);
        ui.heading("Timers");
        ui.label(
            RichText::new("Start them from a clock's right-click menu, with Start here, or with: wristless --timer start NAME").weak(),
        );
        let mut remove = None;
        let mut start = None;
        egui::Grid::new("presets").num_columns(6).spacing([8.0, 6.0]).show(ui, |ui| {
            for h in ["Name", "How long", "Sound", "Repeat", "", ""] {
                ui.label(RichText::new(h).weak());
            }
            ui.end_row();
            for (i, p) in self.cfg.timers.iter_mut().enumerate() {
                ui.add_sized([110.0, 22.0], egui::TextEdit::singleline(&mut p.name).hint_text("Name"));
                let valid = timer::parse_duration(&p.duration).is_some();
                let edit = egui::TextEdit::singleline(&mut p.duration).desired_width(70.0).hint_text("10m");
                let edit = if valid { edit } else { edit.text_color(Color32::LIGHT_RED) };
                ui.add_sized([64.0, 22.0], edit).on_hover_text("For example 25m, 1h30m, 90s or 4:30 (minutes:seconds)");
                sound_picker(ui, ("sound", i), &mut p.sound, &sounds, true);
                ui.checkbox(&mut p.repeat, "").on_hover_text("Start again by itself when it runs out (it still rings)");
                if ui.add_enabled(valid, egui::Button::new("Start")).on_hover_text("Start it on this clock").clicked() {
                    start = Some(i);
                }
                if ui.button("Remove").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = start {
            self.timer_request("start", &i.to_string());
        }
        if let Some(i) = remove {
            self.cfg.timers.remove(i);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Add a timer").clicked() {
                self.cfg.timers.push(Preset { duration: "10m".into(), ..Preset::default() });
            }
            if self.cfg.timers != crate::config::default_presets() && ui.button("Restore the default timers").clicked() {
                self.cfg.timers = crate::config::default_presets();
            }
        });

        ui.add_space(10.0);
        self.timer_keys_ui(ui);

        ui.add_space(10.0);
        ui.heading("When a timer runs out");
        let mut test = None;
        let a = &mut self.cfg.alarm;
        egui::Grid::new("alarm").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label("Sound");
            ui.horizontal(|ui| {
                sound_picker(ui, "alarm-sound", &mut a.sound, &sounds, false);
                if ui.button("Test").clicked() {
                    test = Some(a.sound.clone());
                }
            });
            ui.end_row();
            ui.label("Volume");
            ui.add(egui::Slider::new(&mut a.volume, 0..=100).suffix("%"));
            ui.end_row();
            ui.label("Play it");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut a.plays).range(0..=50).suffix(" times"));
                ui.label("every");
                ui.add(egui::DragValue::new(&mut a.every).range(1..=120).suffix(" s"));
                ui.label(RichText::new("(0 times: until you dismiss it)").weak());
            });
            ui.end_row();
            ui.label("Flash for");
            ui.horizontal(|ui| {
                let mut minutes = a.flash_for / 60;
                if ui.add(egui::DragValue::new(&mut minutes).range(0..=600).suffix(" min")).changed() {
                    a.flash_for = minutes * 60;
                }
                ui.label(RichText::new("(0: until you click it)").weak());
            });
            ui.end_row();
        });
        ui.checkbox(&mut a.show_hidden_clocks, "Show clocks that only appear with the shortcut while their timer rings")
            .on_hover_text("Never over fullscreen games: there it only plays the sound.");
        if let Some(name) = test {
            match sound::resolve(&name, &self.paths.sounds) {
                Some(path) => self.player.play(&path, self.cfg.alarm.volume),
                None => self.player.stop(),
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Open sounds folder").clicked() {
                let _ = std::fs::create_dir_all(&self.paths.sounds);
                util::open_path(&self.paths.sounds.to_string_lossy());
            }
            ui.label(RichText::new("Put your own .mp3 or .wav files in it: they appear in the sound lists.").weak());
        });

        ui.add_space(10.0);
        ui.heading("Connect other apps");
        ui.label(
            "Run a command whenever a timer or stopwatch starts, pauses, resumes, rings or stops: flash a smart light, \
             post to a webhook, pause your music, log your focus time…",
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.cfg.timer_command)
                    .desired_width(ui.available_width() - 70.0)
                    .hint_text(if cfg!(windows) {
                        "e.g. curl -d %WRISTLESS_EVENT% https://ntfy.sh/my-timers"
                    } else {
                        "e.g. curl -d \"$WRISTLESS_EVENT\" https://ntfy.sh/my-timers"
                    })
                    .font(egui::TextStyle::Monospace),
            );
            if ui.add_enabled(!self.cfg.timer_command.trim().is_empty(), egui::Button::new("Test")).clicked() {
                let now = timer::now();
                let run = timer::Run::timer("Test", 60, "", false, now);
                timer::run_hook(&self.cfg.timer_command, "test", &self.selected, &run, now, &self.paths.timers_json);
            }
        });
        egui::CollapsingHeader::new("How it works").show(ui, |ui| {
            let var = |n: &str| if cfg!(windows) { format!("%{n}%") } else { format!("${n}") };
            ui.label(format!(
                "The command gets the details in environment variables: {} (start, pause, resume, add, done, stop or test), {}, \
                 {} (timer or stopwatch), {}, {} (left or counted) and {}.",
                var("WRISTLESS_EVENT"),
                var("WRISTLESS_CLOCK"),
                var("WRISTLESS_KIND"),
                var("WRISTLESS_LABEL"),
                var("WRISTLESS_SECONDS"),
                var("WRISTLESS_TOTAL")
            ));
            ui.label(format!(
                "Status bars and scripts can also read every timer from {} (rewritten only when something changes; running \
                 timers carry ends_at as a Unix time), or print it with: wristless --timer status",
                self.paths.timers_json.display()
            ));
            ui.label(
                "And anything that can run a program (hotkey tools, stream decks, scripts) can drive the timers: \
                 wristless --timer start 25m, --timer start Tea, --timer stopwatch, --timer toggle, --timer add 5m, \
                 --timer reset. Add --clock c2 for another clock.",
            );
        });
    }

    fn timer_keys_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Keyboard shortcuts");
        ui.label(
            RichText::new(
                "Work anywhere, even in fullscreen games, without taking focus. They act on the clock with a timer, \
                 or the first clock. Pause / resume also starts a stopwatch when nothing runs.",
            )
            .weak(),
        );
        if let Some(i) = self.recording_timer_key
            && let Some(result) = ui.input(|inp| recorded_shortcut(&inp.events))
        {
            self.recording_timer_key = None;
            self.timer_key_error = None;
            match result {
                Ok(text) => {
                    let used_here = text == self.cfg.shortcut
                        || self.cfg.timer_keys.iter().enumerate().any(|(j, k)| j != i && k.keys.eq_ignore_ascii_case(&text));
                    let unchanged = self.cfg.timer_keys.get(i).is_some_and(|k| k.keys == text);
                    if used_here {
                        self.timer_key_error = Some(format!("{text} is already used by another Wristless shortcut."));
                    } else if !unchanged {
                        match crate::shortcut::check_available(&text) {
                            Ok(()) => {
                                if let Some(k) = self.cfg.timer_keys.get_mut(i) {
                                    k.keys = text;
                                }
                            }
                            Err(e) => self.timer_key_error = Some(e),
                        }
                    }
                }
                Err(Some(e)) => self.timer_key_error = Some(e),
                Err(None) => {} // cancelled
            }
        }
        let names: Vec<String> = self.cfg.timers.iter().map(|p| p.name.clone()).filter(|n| !n.trim().is_empty()).collect();
        let recording = self.recording_timer_key;
        let mut record = None;
        let mut remove = None;
        egui::Grid::new("timer-keys").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
            for (i, k) in self.cfg.timer_keys.iter_mut().enumerate() {
                if recording == Some(i) {
                    ui.add_sized(
                        [130.0, 22.0],
                        egui::Button::new(RichText::new("Press keys… (Esc)").color(Color32::from_rgb(0xff, 0xb0, 0x40))),
                    );
                    ui.ctx().request_repaint();
                } else {
                    let text =
                        if k.keys.trim().is_empty() { RichText::new("Set keys…").weak() } else { RichText::new(&k.keys).monospace() };
                    if ui.add_sized([130.0, 22.0], egui::Button::new(text)).on_hover_text("Click, then press the keys").clicked() {
                        record = Some(i);
                    }
                }
                let label = TIMER_KEY_ACTIONS.iter().find(|(a, _)| *a == k.action).map_or(k.action.as_str(), |(_, l)| *l);
                egui::ComboBox::from_id_salt(("timer-key-action", i)).selected_text(label).width(150.0).show_ui(ui, |ui| {
                    for (action, label) in TIMER_KEY_ACTIONS {
                        let r = ui.selectable_value(&mut k.action, action.to_string(), *label);
                        if *action == "toggle" {
                            r.on_hover_text("Starts a stopwatch if nothing runs, and dismisses a ringing timer");
                        }
                    }
                });
                match k.action.as_str() {
                    "start" => {
                        egui::ComboBox::from_id_salt(("timer-key-what", i)).selected_text(&k.what).width(90.0).show_ui(ui, |ui| {
                            for n in &names {
                                ui.selectable_value(&mut k.what, n.clone(), n);
                            }
                        });
                    }
                    "add" => {
                        let valid = timer::parse_duration(&k.what).is_some();
                        let edit = egui::TextEdit::singleline(&mut k.what).hint_text("1m");
                        let edit = if valid { edit } else { edit.text_color(Color32::LIGHT_RED) };
                        ui.add_sized([90.0, 22.0], edit).on_hover_text("How much: 1m, 5m, 30s…");
                    }
                    _ => drop(ui.label("")),
                }
                ui.horizontal(|ui| {
                    if !k.keys.is_empty() && ui.button("Clear").clicked() {
                        k.keys.clear();
                    }
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
                ui.end_row();
            }
        });
        if let Some(i) = record {
            self.recording_timer_key = Some(i);
            self.timer_key_error = None;
        }
        if let Some(i) = remove {
            self.cfg.timer_keys.remove(i);
            self.recording_timer_key = None;
        }
        if let Some(e) = &self.timer_key_error {
            ui.colored_label(Color32::LIGHT_RED, e);
        }
        if ui.button("+ Add a shortcut").clicked() {
            self.cfg.timer_keys.push(TimerKey { action: "toggle".into(), ..TimerKey::default() });
        }
    }

    fn about_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading(format!("Wristless {}", env!("CARGO_PKG_VERSION")));
        ui.label("A tiny desktop clock with AI-friendly watch faces. Free and open source (MIT).");
        ui.add_space(6.0);
        self.updates_ui(ui);
        ui.add_space(10.0);
        ui.hyperlink_to("Website", "https://urepthor.github.io/wristless/");
        ui.hyperlink_to("Source code & release notes", "https://github.com/Urepthor/wristless");
        ui.hyperlink_to("Report a problem", "https://github.com/Urepthor/wristless/issues");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Open settings folder").clicked() {
                util::open_path(&self.paths.dir.to_string_lossy());
            }
        });
        ui.label(RichText::new(format!("Settings file: {}", self.paths.settings.display())).weak());
    }
}

impl SettingsApp {
    fn updates_ui(&mut self, ui: &mut egui::Ui) {
        use crate::update::Status;
        ui.checkbox(&mut self.cfg.check_for_updates, "Check for updates automatically")
            .on_hover_text("About once a day Wristless asks GitHub which version is the newest. Nothing about you is sent. New versions show up in the right-click menu, never as a popup.");
        let result = self.update_check.as_ref().map(|r| r.lock().map(|g| g.clone()).unwrap_or(None));
        ui.horizontal_wrapped(|ui| {
            let checking = matches!(result, Some(None));
            if ui.add_enabled(!checking && !self.update_requested, egui::Button::new("Check now")).clicked() {
                let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
                self.update_check = Some(slot.clone());
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let r = crate::update::check();
                    if let Ok(mut g) = slot.lock() {
                        *g = Some(r);
                    }
                    ctx.request_repaint();
                });
            }
            match &result {
                Some(None) => drop(ui.label("Checking…")),
                Some(Some(Ok(Status::Available(r)))) => {
                    ui.colored_label(Color32::from_rgb(0x5f, 0xd3, 0x9a), format!("Wristless {} is available.", r.version));
                    if self.update_requested {
                        ui.label("Updating… Wristless will restart in a moment.");
                    } else if ui.button("Update now").clicked() {
                        let _ = std::fs::write(&self.paths.update_request, "");
                        self.update_requested = true;
                    }
                    ui.hyperlink_to("What's new", &r.page);
                }
                Some(Some(Ok(_))) => drop(ui.label("You have the latest version.")),
                Some(Some(Err(e))) => drop(ui.colored_label(Color32::LIGHT_RED, format!("Couldn't check: {e}"))),
                None => {}
            }
        });
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_disk();
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        let before = self.cfg.clone();

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(6.0);
            if let Some(err) = &self.load_error {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    format!("settings.toml has an error, so changes won't be saved until it's fixed:\n{err}"),
                );
                if ui.button("Reset settings to defaults").clicked() {
                    self.load_error = None;
                    self.cfg = Config::default();
                    self.selected = self.cfg.clocks[0].id.clone();
                }
            }
            ui.horizontal(|ui| {
                ui.label("Clock:");
                let names: Vec<(String, String)> = self
                    .cfg
                    .clocks
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let n = if c.label.is_empty() { format!("Clock {}", i + 1) } else { c.label.clone() };
                        (c.id.clone(), format!("{n} · {}", self.lib.get(&c.face).name))
                    })
                    .collect();
                let current =
                    names.iter().find(|(id, _)| *id == self.selected).map(|(_, n)| n.clone()).unwrap_or_else(|| "No clocks".into());
                egui::ComboBox::from_id_salt("which").selected_text(current).width(200.0).show_ui(ui, |ui| {
                    for (id, name) in &names {
                        ui.selectable_value(&mut self.selected, id.clone(), name);
                    }
                });
                if ui.button("+ Add clock").clicked() {
                    let template = self.cfg.clock(&self.selected).cloned().or_else(|| State::load(&self.paths.state).last_removed);
                    self.selected = self.cfg.add_clock(template.as_ref());
                }
                if self.cfg.clock(&self.selected).is_some() && ui.button("Remove").clicked() {
                    self.cfg.clocks.retain(|c| c.id != self.selected);
                    self.selected = self.cfg.clocks.first().map(|c| c.id.clone()).unwrap_or_default();
                }
            });
            if self.cfg.clock(&self.selected).is_some() {
                self.preview_ui(ui);
            }
            ui.add_space(6.0);
        });

        egui::Panel::left("tabs").exact_size(140.0).resizable(false).show(ui, |ui| {
            ui.add_space(8.0);
            for (tab, label) in [
                (Tab::Clock, "Clock"),
                (Tab::Appearance, "Appearance"),
                (Tab::Face, "Watch face"),
                (Tab::Behaviour, "Behaviour"),
                (Tab::Timers, "Timers & sounds"),
                (Tab::About, "About"),
            ] {
                if ui.add_sized([124.0, 30.0], egui::Button::selectable(self.tab == tab, label)).clicked() {
                    self.tab = tab;
                }
            }
        });

        egui::CentralPanel::default_margins().show(ui, |ui| {
            if self.cfg.clock(&self.selected).is_none() && !matches!(self.tab, Tab::Behaviour | Tab::Timers | Tab::About) {
                ui.label("There are no clocks. Click \"+ Add clock\" above.");
                return;
            }
            egui::ScrollArea::vertical().id_salt("content").show(ui, |ui| match self.tab {
                Tab::Clock => {
                    if let Some(c) = self.cfg.clock_mut(&self.selected) {
                        Self::clock_tab(c, &mut self.custom_date, ui);
                    }
                }
                Tab::Appearance => self.appearance_tab(ui),
                Tab::Face => self.face_tab(ui),
                Tab::Behaviour => self.behaviour_tab(ui),
                Tab::Timers => self.timers_tab(ui),
                Tab::About => self.about_tab(ui),
            });
        });

        if self.cfg != before {
            self.save();
        }
    }
}

/// A list of sounds: the built-ins, your own files, "none" and (for timers) "same as the alarm".
fn sound_picker(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut String, sounds: &[String], allow_default: bool) {
    let shown = match value.as_str() {
        "" if allow_default => "Alarm sound".to_string(),
        "" | "none" => "None".to_string(),
        v => std::path::Path::new(v).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| v.to_string()),
    };
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(120.0).show_ui(ui, |ui| {
        if allow_default {
            ui.selectable_value(value, String::new(), "Alarm sound").on_hover_text("The sound set under \"When a timer runs out\"");
        }
        for name in sounds {
            ui.selectable_value(value, name.clone(), name);
        }
        ui.selectable_value(value, "none".to_string(), "None");
    });
}

fn ai_prompt() -> String {
    format!(
        "I want a custom watch face for Wristless, a desktop clock app.\n\
         Follow the specification below exactly and reply with exactly two code blocks: face.toml and face.svg.\n\n\
         The look I want: <DESCRIBE YOUR WATCH FACE HERE>\n\n\
         --- SPECIFICATION (FACES.md) ---\n\n{FACES_MD}"
    )
}

/// The shortcut typed while recording: `Ok("Ctrl+Alt+W")`, `Err(Some(reason))` if it can't be
/// used, `Err(None)` for Esc, or `None` while nothing has been pressed yet.
fn recorded_shortcut(events: &[egui::Event]) -> Option<Result<String, Option<String>>> {
    events.iter().find_map(|e| match e {
        egui::Event::Key { key, pressed: true, modifiers, .. } => Some(shortcut_text(*key, *modifiers)),
        _ => None,
    })
}

fn shortcut_text(key: egui::Key, m: egui::Modifiers) -> Result<String, Option<String>> {
    use egui::Key;
    if key == Key::Escape && !m.any() {
        return Err(None);
    }
    // egui's key names mostly match what the shortcut parser expects; a few differ.
    let name = match key {
        Key::Equals => "Equal",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        Key::Backtick => "Backquote",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowDown => "ArrowDown",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowRight => "ArrowRight",
        k => k.name(),
    };
    let function_key = name.len() > 1 && name.starts_with('F') && name[1..].chars().all(|c| c.is_ascii_digit());
    let mut parts = Vec::new();
    if m.ctrl {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    if m.mac_cmd {
        parts.push("Cmd");
    }
    if parts.is_empty() && !function_key {
        return Err(Some("Add Ctrl, Alt or Shift (or use an F-key), so the shortcut doesn't block normal typing.".into()));
    }
    parts.push(name);
    let text = parts.join("+");
    crate::shortcut::parse(&text).map(|_| text).map_err(|_| Some(format!("{name} can't be used in a shortcut. Try another key.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Key, Modifiers};

    #[test]
    fn recorded_shortcuts() {
        let ctrl_alt = Modifiers { ctrl: true, alt: true, ..Default::default() };
        assert_eq!(shortcut_text(Key::W, ctrl_alt), Ok("Ctrl+Alt+W".into()));
        assert_eq!(shortcut_text(Key::Backtick, Modifiers::SHIFT), Ok("Shift+Backquote".into()));
        assert_eq!(shortcut_text(Key::F9, Modifiers::NONE), Ok("F9".into()));
        assert_eq!(shortcut_text(Key::Escape, Modifiers::NONE), Err(None));
        assert!(matches!(shortcut_text(Key::W, Modifiers::NONE), Err(Some(_))));
    }
}
