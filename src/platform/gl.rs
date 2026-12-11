//! macOS and Linux: show the rendered pixels in a transparent window through a tiny OpenGL
//! texture blit (no shaders). Everything else about the window is plain cross-platform winit.

use std::cell::RefCell;
use std::num::NonZeroU32;

use glow::HasContext;
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::prelude::{NotCurrentGlContext, PossiblyCurrentGlContext};
use glutin::surface::{GlSurface, Surface as GlutinSurface, SurfaceAttributesBuilder, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use resvg::tiny_skia::Pixmap;
use tray_icon::menu::Menu;
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Window, WindowAttributes};

thread_local!(static GL_CONFIG: RefCell<Option<Config>> = const { RefCell::new(None) });

pub struct Surface {
    gl: glow::Context,
    ctx: PossiblyCurrentContext,
    surface: GlutinSurface<WindowSurface>,
    tex: glow::Texture,
    fbo: glow::Framebuffer,
    last: Option<Pixmap>,
}

pub fn create_window(el: &ActiveEventLoop, attrs: WindowAttributes) -> Result<(Window, Surface), String> {
    let attrs = attrs.with_transparent(true).with_inner_size(winit::dpi::PhysicalSize::new(64, 64));
    let existing = GL_CONFIG.with(|c| c.borrow().clone());
    let (window, config) = match existing {
        Some(config) => (glutin_winit::finalize_window(el, attrs, &config).map_err(|e| e.to_string())?, config),
        None => {
            let template = ConfigTemplateBuilder::new().with_alpha_size(8).with_transparency(true);
            let (window, config) = DisplayBuilder::new()
                .with_window_attributes(Some(attrs))
                .build(el, template, |configs| {
                    configs
                        .reduce(|a, b| {
                            if b.supports_transparency().unwrap_or(false) && !a.supports_transparency().unwrap_or(false) { b } else { a }
                        })
                        .unwrap()
                })
                .map_err(|e| e.to_string())?;
            GL_CONFIG.with(|c| *c.borrow_mut() = Some(config.clone()));
            (window.ok_or("no window created")?, config)
        }
    };
    let display = config.display();
    let raw = window.window_handle().ok().map(|h| h.as_raw());
    let not_current = unsafe {
        display.create_context(&config, &ContextAttributesBuilder::new().build(raw)).or_else(|_| {
            display.create_context(&config, &ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(None)).build(raw))
        })
    }
    .map_err(|e| e.to_string())?;
    let surface_attrs = window.build_surface_attributes(SurfaceAttributesBuilder::new()).map_err(|e| e.to_string())?;
    let surface = unsafe { display.create_window_surface(&config, &surface_attrs) }.map_err(|e| e.to_string())?;
    let ctx = not_current.make_current(&surface).map_err(|e| e.to_string())?;
    let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
    let (tex, fbo) = unsafe { (gl.create_texture()?, gl.create_framebuffer()?) };
    Ok((window, Surface { gl, ctx, surface, tex, fbo, last: None }))
}

impl Surface {
    pub fn present(&mut self, window: &Window, pixmap: Pixmap, _solid_hit: bool) {
        let size = window.inner_size();
        if size.width != pixmap.width() || size.height != pixmap.height() {
            let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(pixmap.width(), pixmap.height()));
        }
        self.last = Some(pixmap);
        self.redraw(window);
    }

    pub fn after_window_change(&mut self, window: &Window) {
        self.redraw(window);
    }

    pub fn resized(&mut self, window: &Window) {
        let size = window.inner_size();
        if let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) {
            self.surface.resize(&self.ctx, w, h);
        }
        self.redraw(window);
    }

    pub fn redraw(&mut self, window: &Window) {
        let Some(px) = &self.last else { return };
        let (w, h) = (px.width() as i32, px.height() as i32);
        let win = window.inner_size();
        let gl = &self.gl;
        unsafe {
            if self.ctx.make_current(&self.surface).is_err() {
                return;
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(px.data())),
            );
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.fbo));
            gl.framebuffer_texture_2d(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.tex), 0);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
            gl.viewport(0, 0, win.width as i32, win.height as i32);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            // Pixmaps are top-down, OpenGL is bottom-up: flip while copying.
            let top = win.height as i32;
            gl.blit_framebuffer(0, 0, w, h, 0, top, w, top - h, glow::COLOR_BUFFER_BIT, glow::NEAREST);
            let _ = self.surface.swap_buffers(&self.ctx);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_texture(self.tex);
            self.gl.delete_framebuffer(self.fbo);
        }
    }
}

/// Pinning is handled by winit's window level on these platforms.
pub fn maintain() {}

pub fn set_level(window: &Window, pinned: bool) {
    window.set_window_level(if pinned { winit::window::WindowLevel::AlwaysOnBottom } else { winit::window::WindowLevel::AlwaysOnTop });
}

pub fn set_click_through(window: &Window, on: bool) {
    let _ = window.set_cursor_hittest(!on);
}

pub fn set_hidden(window: &Window, hidden: bool) {
    window.set_visible(!hidden);
}

/// Whether the mouse pointer is over this clock (click-through clocks get no mouse events, so ask
/// the system). `None` where the system won't say, such as on Wayland: then mouse events decide.
pub fn cursor_over(window: &Window) -> Option<bool> {
    let pos = window.outer_position().ok()?;
    let size = window.outer_size();
    #[cfg(target_os = "macos")]
    let (x, y) = {
        // Points from the top left of the main display, like winit's logical window positions.
        let p = mac::cursor()?;
        let s = window.scale_factor();
        (p.0 * s, p.1 * s)
    };
    #[cfg(not(target_os = "macos"))]
    let (x, y) = {
        let p = x11::pointer()?;
        (p.0 as f64, p.1 as f64)
    };
    let (l, t) = (pos.x as f64, pos.y as f64);
    Some(x >= l && x < l + size.width as f64 && y >= t && y < t + size.height as f64)
}

/// Whether `key` is held down right now, whichever app has focus.
pub fn key_held(key: crate::config::GrabKey) -> bool {
    #[cfg(target_os = "macos")]
    return mac::key_held(key);
    #[cfg(not(target_os = "macos"))]
    return x11::key_held(key);
}

#[cfg(target_os = "macos")]
mod mac {
    use crate::config::GrabKey;
    use std::ffi::c_void;

    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *mut c_void) -> CGPoint;
        fn CGEventSourceFlagsState(state: i32) -> u64;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    pub fn cursor() -> Option<(f64, f64)> {
        unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return None;
            }
            let p = CGEventGetLocation(event);
            CFRelease(event);
            Some((p.x, p.y))
        }
    }

    pub fn key_held(key: GrabKey) -> bool {
        let mask = match key {
            GrabKey::Shift => 1 << 17,
            GrabKey::Ctrl => 1 << 18,
            GrabKey::Alt => 1 << 19,
        };
        unsafe { CGEventSourceFlagsState(0) & mask != 0 } // 0 = combined session state
    }
}

/// X11 (and XWayland): ask the X server where the pointer is. libX11 is loaded on first use.
#[cfg(not(target_os = "macos"))]
mod x11 {
    use crate::config::GrabKey;
    use std::cell::OnceCell;
    use x11_dl::xlib;

    thread_local!(static X: OnceCell<Option<(xlib::Xlib, *mut xlib::Display)>> = const { OnceCell::new() });

    /// Root-window pointer position and modifier mask.
    fn query() -> Option<(i32, i32, u32)> {
        X.with(|x| {
            let (lib, display) = x
                .get_or_init(|| {
                    let lib = xlib::Xlib::open().ok()?;
                    let display = unsafe { (lib.XOpenDisplay)(std::ptr::null()) };
                    (!display.is_null()).then_some((lib, display))
                })
                .as_ref()?;
            let (mut root, mut child) = (0, 0);
            let (mut rx, mut ry, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0);
            let ok = unsafe {
                let r = (lib.XDefaultRootWindow)(*display);
                (lib.XQueryPointer)(*display, r, &mut root, &mut child, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask)
            };
            (ok != 0).then_some((rx, ry, mask))
        })
    }

    pub fn pointer() -> Option<(i32, i32)> {
        // On Wayland the X server only sees the pointer over X windows: let mouse events decide.
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return None;
        }
        query().map(|(x, y, _)| (x, y))
    }

    pub fn key_held(key: GrabKey) -> bool {
        let mask = match key {
            GrabKey::Shift => xlib::ShiftMask,
            GrabKey::Ctrl => xlib::ControlMask,
            GrabKey::Alt => xlib::Mod1Mask,
        };
        query().is_some_and(|(_, _, m)| m & mask != 0)
    }
}

/// Fullscreen detection isn't implemented on macOS/Linux yet.
pub fn fullscreen_monitor() -> Option<[i32; 4]> {
    None
}

/// Usable monitor areas; empty means "use the full monitor rectangles from winit".
pub fn work_areas() -> Vec<[i32; 4]> {
    Vec::new()
}

/// Menus follow the system theme automatically on macOS and Linux.
pub fn sync_theme() {}

/// macOS: apps in /Applications are found by Spotlight. Linux: packages install a menu entry;
/// for the AppImage or tarball, add one to ~/.local/share/applications so it shows up in search.
pub fn register_app() {
    #[cfg(not(target_os = "macos"))]
    {
        let Ok(exe) = std::env::current_exe() else { return };
        if exe.starts_with("/usr") {
            return;
        }
        let target = std::env::var("APPIMAGE").unwrap_or_else(|_| exe.to_string_lossy().to_string());
        let Some(data) = dirs::data_dir() else { return };
        let icon = data.join("icons/hicolor/256x256/apps/wristless.png");
        if !icon.exists() {
            let _ = std::fs::create_dir_all(icon.parent().unwrap());
            let _ = crate::render::render_static(crate::render::ICON_SVG, 256).save_png(&icon);
        }
        let entry = format!(
            "[Desktop Entry]
Type=Application
Name=Wristless
Comment=A tiny desktop clock
Exec=\"{target}\"
Icon=wristless
Terminal=false
Categories=Utility;Clock;
"
        );
        let path = data.join("applications/wristless.desktop");
        if std::fs::read_to_string(&path).ok().as_deref() != Some(entry.as_str()) {
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let _ = std::fs::write(&path, entry);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn show_context_menu(window: &Window, menu: &Menu) {
    use tray_icon::menu::ContextMenu;
    use winit::raw_window_handle::RawWindowHandle;
    if let Ok(RawWindowHandle::AppKit(h)) = window.window_handle().map(|h| h.as_raw()) {
        unsafe { menu.show_context_menu_for_nsview(h.ns_view.as_ptr() as _, None) };
    }
}

/// Linux: GTK context menus need a GTK window, so the clock menu lives in the tray icon instead.
#[cfg(not(target_os = "macos"))]
pub fn show_context_menu(_window: &Window, _menu: &Menu) {}

pub fn attach_console() {}
