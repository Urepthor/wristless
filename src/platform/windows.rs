//! Windows: per-pixel transparent "layered" windows drawn with UpdateLayeredWindow
//! (no GPU, nearly zero memory), plus a few desktop niceties.

use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::c_void;

use resvg::tiny_skia::Pixmap;
use tray_icon::menu::{ContextMenu, Menu};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject, SetWindowRgn,
};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};

use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, QUERY_USER_NOTIFICATION_STATE, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    SetWindowSubclass,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GW_HWNDNEXT, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW,
    GetWindowRect, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, IsZoomed, MA_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WINDOWPOS, WM_MOUSEACTIVATE, WM_WINDOWPOSCHANGING, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

pub struct Surface {
    hwnd: HWND,
    dib: Option<Dib>,
    last: Option<Pixmap>,
    solid_hit: bool,
}

struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: u32,
    h: u32,
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp as HGDIOBJ);
            DeleteDC(self.dc);
        }
    }
}

thread_local! {
    /// Our clock windows that are pinned to the desktop.
    static PINNED: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
    /// All our clock windows.
    static OURS: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
}

fn hwnd_of(window: &Window) -> HWND {
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND,
        _ => std::ptr::null_mut(),
    }
}

pub fn create_window(el: &ActiveEventLoop, attrs: WindowAttributes) -> Result<(Window, Surface), String> {
    // Start at 1x1 so nothing visible flashes before the first layered frame is drawn.
    let window = el.create_window(attrs.with_inner_size(winit::dpi::PhysicalSize::new(1, 1))).map_err(|e| e.to_string())?;
    let hwnd = hwnd_of(&window);
    OURS.with(|o| o.borrow_mut().insert(hwnd as usize));
    unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), 1, 0) };

    let s = Surface { hwnd, dib: None, last: None, solid_hit: true };
    s.fix_styles();
    Ok((window, s))
}

impl Surface {
    /// Show new pixels. `solid_hit` keeps fully transparent pixels clickable, so the whole clock can be dragged.
    pub fn present(&mut self, _window: &Window, pixmap: Pixmap, solid_hit: bool) {
        self.solid_hit = solid_hit;
        self.last = Some(pixmap);
        self.draw();
    }

    /// winit rewrites the window's extended styles whenever it changes window state (level,
    /// click-through, visibility). Put back what layered drawing needs and redraw.
    pub fn after_window_change(&mut self, _window: &Window) {
        self.fix_styles();
        self.draw();
    }

    pub fn redraw(&mut self, _window: &Window) {}
    pub fn resized(&mut self, _window: &Window) {}

    fn fix_styles(&self) {
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
            let want = (ex | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) & !WS_EX_APPWINDOW;
            if want != ex {
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, want as isize);
            }
            // No frame styles: with a caption, Windows' theme engine clips layered windows to a
            // region that isn't updated when the clock is resized, cutting the face off.
            let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE) as u32;
            let want = (style | WS_POPUP) & !(WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX);
            if want != style {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, want as isize);
                SetWindowPos(
                    self.hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
            SetWindowRgn(self.hwnd, std::ptr::null_mut(), 0);
        }
    }

    fn draw(&mut self) {
        let Some(px) = &self.last else { return };
        let (w, h) = (px.width(), px.height());
        let resized = self.dib.as_ref().is_none_or(|d| d.w != w || d.h != h);
        if resized {
            self.dib = Dib::new(w, h);
        }
        let Some(dib) = &self.dib else { return };
        unsafe {
            let dst = std::slice::from_raw_parts_mut(dib.bits, (w * h * 4) as usize);
            for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(px.data().as_chunks::<4>().0) {
                // RGBA premultiplied -> BGRA premultiplied. Alpha 1 keeps "empty" pixels clickable.
                let a = if s[3] == 0 && self.solid_hit { 1 } else { s[3] };
                d.copy_from_slice(&[s[2], s[1], s[0], a]);
            }
            let size = SIZE { cx: w as i32, cy: h as i32 };
            let src = POINT { x: 0, y: 0 };
            let blend =
                BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let update =
                || UpdateLayeredWindow(self.hwnd, std::ptr::null_mut(), std::ptr::null(), &size, dib.dc, &src, 0, &blend, ULW_ALPHA);
            if update() == 0 {
                // A clock hidden and shown again before its first frame (one that starts hidden behind a
                // game or until the shortcut) can get stuck in the other layered mode, where every update
                // fails. Switching WS_EX_LAYERED off and on resets it.
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
                update();
            }
            if resized {
                SetWindowRgn(self.hwnd, std::ptr::null_mut(), 0);
            }
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        OURS.with(|o| o.borrow_mut().remove(&(self.hwnd as usize)));
        PINNED.with(|p| p.borrow_mut().remove(&(self.hwnd as usize)));
    }
}

impl Dib {
    fn new(w: u32, h: u32) -> Option<Dib> {
        unsafe {
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp as HGDIOBJ);
            Some(Dib { dc, bmp, old, bits: bits as *mut u8, w, h })
        }
    }
}

/// Keep pinned clocks at the bottom of the window stack, and never steal focus when clicked.
unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_WINDOWPOSCHANGING if is_pinned(hwnd) => {
                let pos = &mut *(lp as *mut WINDOWPOS);
                pos.hwndInsertAfter = desktop_slot();
                pos.flags &= !SWP_NOZORDER;
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

fn is_pinned(hwnd: HWND) -> bool {
    PINNED.with(|p| p.borrow().contains(&(hwnd as usize)))
}

fn is_ours(hwnd: HWND) -> bool {
    OURS.with(|o| o.borrow().contains(&(hwnd as usize)))
}

fn class_is(hwnd: HWND, names: &[&str]) -> bool {
    let mut buf = [0u16; 32];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    names.contains(&class.as_str())
}

/// Where pinned clocks belong: directly above the desktop window. Returns the window to insert
/// after (i.e. the first real window above the desktop), or HWND_TOP when the desktop itself is in
/// front, which is what "Show desktop" (Win+D) does.
fn desktop_slot() -> HWND {
    unsafe {
        let progman = FindWindowW(windows_sys::w!("Progman"), std::ptr::null());
        if progman.is_null() {
            return HWND_BOTTOM;
        }
        let mut above = GetWindow(progman, GW_HWNDPREV);
        while !above.is_null() && (is_ours(above) || class_is(above, &["WorkerW"])) {
            above = GetWindow(above, GW_HWNDPREV);
        }
        let topmost = !above.is_null() && GetWindowLongPtrW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
        if above.is_null() || topmost { HWND_TOP } else { above }
    }
}

/// Tell the platform layer whether this clock is pinned to the desktop.
pub fn set_level(window: &Window, pinned: bool) {
    let hwnd = hwnd_of(window);
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    unsafe {
        // Drop always-on-top first; then (if pinned) let maintain() slot it just above the desktop.
        PINNED.with(|p| p.borrow_mut().remove(&(hwnd as usize)));
        SetWindowPos(hwnd, if pinned { HWND_NOTOPMOST } else { HWND_TOPMOST }, 0, 0, 0, 0, flags);
    }
    if pinned {
        PINNED.with(|p| p.borrow_mut().insert(hwnd as usize));
        maintain();
    }
}

/// Let mouse clicks pass straight through the clock to whatever is underneath.
pub fn set_click_through(window: &Window, on: bool) {
    let hwnd = hwnd_of(window);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let want = if on { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT };
        if want != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want as isize);
        }
    }
}

/// Hide or show a clock without ever activating it (showing must not steal focus from a game).
pub fn set_hidden(window: &Window, hidden: bool) {
    unsafe { ShowWindow(hwnd_of(window), if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
}

/// Called once per second: keep pinned clocks directly above the desktop, whatever happened to
/// the window stack in the meantime (Win+D, apps being minimized, Explorer restarting...).
pub fn maintain() {
    let pinned: Vec<usize> = PINNED.with(|p| p.borrow().iter().copied().collect());
    for w in pinned {
        let w = w as HWND;
        unsafe {
            // Already in place if the next real window below us is the desktop.
            let mut below = GetWindow(w, GW_HWNDNEXT);
            while !below.is_null() && (is_ours(below) || class_is(below, &["WorkerW"])) {
                below = GetWindow(below, GW_HWNDNEXT);
            }
            let in_place = !below.is_null() && class_is(below, &["Progman"]);
            if !in_place {
                SetWindowPos(w, desktop_slot(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
}

/// Whether the mouse pointer is over this clock. Works for click-through clocks too, which get no
/// mouse events.
pub fn cursor_over(window: &Window) -> Option<bool> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT { x: 0, y: 0 };
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { GetCursorPos(&mut p) != 0 && GetWindowRect(hwnd_of(window), &mut r) != 0 };
    ok.then_some(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom)
}

/// Whether `key` is held down right now, whichever app has focus.
pub fn key_held(key: crate::config::GrabKey) -> bool {
    use crate::config::GrabKey;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
    let vk = match key {
        GrabKey::Ctrl => VK_CONTROL,
        GrabKey::Shift => VK_SHIFT,
        GrabKey::Alt => VK_MENU,
    };
    unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}

/// The monitor (as [x, y, width, height]) where a fullscreen app is in front: an exclusive-fullscreen
/// or borderless-windowed game, a fullscreen video, or a presentation. `None` when there is none.
pub fn fullscreen_monitor() -> Option<[i32; 4]> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null()
            || is_ours(fg)
            || class_is(
                fg,
                &[
                    "Progman",
                    "WorkerW",
                    "Shell_TrayWnd",
                    "Shell_SecondaryTrayWnd",
                    "NotifyIconOverflowWindow",
                    "Windows.UI.Core.CoreWindow", // emoji panel, touch keyboard: span the screen while open
                ],
            )
        {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return None;
        }
        let m = info.rcMonitor;
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(fg, &mut r);
        let style = GetWindowLongPtrW(fg, GWL_STYLE) as u32;
        let borderless =
            covers_like_fullscreen([r.left, r.top, r.right, r.bottom], [m.left, m.top, m.right, m.bottom], style, IsZoomed(fg) != 0);
        // Exclusive fullscreen (Direct3D) and presentation mode, as reported by Windows itself.
        let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
        let reported =
            SHQueryUserNotificationState(&mut state) >= 0 && matches!(state, QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE);
        (borderless || reported).then(|| [m.left, m.top, m.right - m.left, m.bottom - m.top])
    }
}

/// Borderless fullscreen: the window (left, top, right, bottom) covers its whole monitor, taskbar
/// included. Ordinary windows that fill the screen don't count: maximized or snapped ones overhang the
/// edges by their invisible resize border, and on a monitor without a taskbar (or with an auto-hiding
/// one) they cover it completely too.
fn covers_like_fullscreen(r: [i32; 4], m: [i32; 4], style: u32, zoomed: bool) -> bool {
    let covers = r[0] <= m[0] && r[1] <= m[1] && r[2] >= m[2] && r[3] >= m[3];
    let overhangs_with_frame = r != m && style & WS_THICKFRAME != 0;
    let maximized_window = zoomed && style & WS_CAPTION == WS_CAPTION;
    covers && !overhangs_with_frame && !maximized_window
}

pub fn show_context_menu(window: &Window, menu: &Menu) {
    unsafe { menu.show_context_menu_for_hwnd(hwnd_of(window) as isize, None) };
}

/// GUI programs have no console; attach to the parent's so `--check-face` output is visible.
pub fn attach_console() {
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if h.is_null() || h == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Make right-click and tray menus follow the Windows light/dark app theme. Cheap enough to call
/// every second, so switching the system theme applies right away.
pub fn sync_theme() {
    use std::sync::atomic::{AtomicU8, Ordering};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    static LAST: AtomicU8 = AtomicU8::new(0); // 0 = unknown, 2 = dark, 3 = light

    let mut light: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let ok = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut light as *mut u32 as *mut c_void,
            &mut size,
        )
    } == 0;
    // uxtheme's SetPreferredAppMode: 2 = force dark, 3 = force light.
    let mode: u8 = if ok && light == 0 { 2 } else { 3 };
    if LAST.swap(mode, Ordering::Relaxed) == mode {
        return;
    }
    unsafe {
        let ux = LoadLibraryW(windows_sys::w!("uxtheme.dll"));
        if ux.is_null() {
            return;
        }
        // Undocumented but stable since Windows 10 1903: ordinal 135 = SetPreferredAppMode, 136 = FlushMenuThemes.
        if let Some(set_mode) = GetProcAddress(ux, 135 as *const u8) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            set_mode(mode as i32);
        }
        if let Some(flush) = GetProcAddress(ux, 136 as *const u8) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}

/// Put a "Wristless" shortcut in the Start menu (so it can be found with Windows Search),
/// pointing at this copy of the program. Only rewritten when it would change.
pub fn register_app() {
    if let Ok(exe) = std::env::current_exe() {
        register_app_at(&exe);
    }
}

pub fn register_app_at(exe: &std::path::Path) {
    let Some(data) = dirs::data_dir() else { return };
    let programs = data.join(r"Microsoft\Windows\Start Menu\Programs");
    let lnk = programs.join("Wristless.lnk");
    let tmp = std::env::temp_dir().join(format!("wristless-{}.lnk", std::process::id()));
    let Ok(mut link) = mslnk::ShellLink::new(exe) else { return };
    link.set_name(Some("A tiny desktop clock".into()));
    link.set_working_dir(exe.parent().map(|p| p.to_string_lossy().to_string()));
    link.set_icon_location(Some(exe.to_string_lossy().to_string()));
    if link.create_lnk(&tmp).is_ok() {
        if std::fs::read(&tmp).ok() != std::fs::read(&lnk).ok() {
            let _ = std::fs::create_dir_all(&programs);
            let _ = std::fs::copy(&tmp, &lnk);
        }
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Usable area of each monitor (without the taskbar), as [x, y, width, height].
pub fn work_areas() -> Vec<[i32; 4]> {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> windows_sys::core::BOOL {
        unsafe {
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(m, &mut info) != 0 {
                let r = info.rcWork;
                (*(out as *mut Vec<[i32; 4]>)).push([r.left, r.top, r.right - r.left, r.bottom - r.top]);
            }
        }
        1
    }
    let mut out: Vec<[i32; 4]> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut out as *mut _ as LPARAM) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: [i32; 4] = [1606, 1440, 3526, 2520];

    #[test]
    fn snapped_window_on_a_monitor_without_taskbar_is_not_fullscreen() {
        // Chrome snapped to fill a secondary monitor: overhangs by its 7 px resize border.
        let chrome = [1599, 1440, 3533, 2527];
        assert!(!covers_like_fullscreen(chrome, MONITOR, WS_CAPTION | WS_THICKFRAME, false));
    }

    #[test]
    fn borderless_games_and_fullscreen_video_are_fullscreen() {
        assert!(covers_like_fullscreen(MONITOR, MONITOR, WS_POPUP, false)); // exact fit
        assert!(covers_like_fullscreen(MONITOR, MONITOR, WS_POPUP | WS_THICKFRAME, false)); // exact fit, resizable style
        let oversized = [1600, 1434, 3532, 2526];
        assert!(covers_like_fullscreen(oversized, MONITOR, WS_POPUP, false)); // no frame to overhang with
    }

    #[test]
    fn ordinary_windows_are_not_fullscreen() {
        assert!(!covers_like_fullscreen([1606, 1440, 3526, 2480], MONITOR, WS_CAPTION | WS_THICKFRAME, true)); // taskbar visible
        assert!(!covers_like_fullscreen(MONITOR, MONITOR, WS_CAPTION | WS_THICKFRAME, true)); // maximized, exact fit
        assert!(!covers_like_fullscreen([1700, 1500, 2500, 2000], MONITOR, WS_POPUP, false)); // a small window
    }
}
