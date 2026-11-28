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
    DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};

use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    SHQueryUserNotificationState, SetWindowSubclass,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GW_HWNDNEXT, GW_HWNDPREV, GWL_EXSTYLE, GetClassNameW, GetWindow, GetWindowLongPtrW, HWND_BOTTOM, HWND_TOP, MA_NOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ULW_ALPHA, UpdateLayeredWindow, WINDOWPOS,
    WM_MOUSEACTIVATE, WM_WINDOWPOSCHANGING, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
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
        }
    }

    fn draw(&mut self) {
        let Some(px) = &self.last else { return };
        let (w, h) = (px.width(), px.height());
        if self.dib.as_ref().is_none_or(|d| d.w != w || d.h != h) {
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
            UpdateLayeredWindow(self.hwnd, std::ptr::null_mut(), std::ptr::null(), &size, dib.dc, &src, 0, &blend, ULW_ALPHA);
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
pub fn set_pinned(window: &Window, pinned: bool) {
    let hwnd = hwnd_of(window);
    PINNED.with(|p| {
        let mut p = p.borrow_mut();
        if pinned { p.insert(hwnd as usize) } else { p.remove(&(hwnd as usize)) }
    });
    maintain();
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

/// True while a fullscreen game, video or presentation is in front.
pub fn fullscreen_app_running() -> bool {
    let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
    let ok = unsafe { SHQueryUserNotificationState(&mut state) } >= 0;
    ok && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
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
