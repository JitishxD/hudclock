//! Win32 integration for GPUI's clock window. The subclass never calls into GPUI.
use std::{cell::Cell, io, ptr, rc::Rc};

use async_channel::{Receiver, Sender};
use gpui::{DevicePixels, Point, Size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::ScreenToClient},
        UI::{
            Accessibility::UiaReturnRawElementProvider, HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*,
        },
    },
    core::w,
};

const TRAY: u32 = WM_APP + 1;
const FIT: u32 = WM_APP + 2;
const HOTKEY: i32 = 1;

mod overlay;
use overlay::Overlay;

pub enum Event {
    ToggleClickThrough,
    Restore,
    Settings,
    MotionChanged,
    Quit,
}

pub fn reduce_motion() -> bool {
    let mut enabled = 1i32;
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) != 0
            && enabled == 0
    }
}

pub struct Desktop {
    hwnd: HWND,
    hotkey: bool,
    tray: Rc<Cell<bool>>,
    overlay: Rc<Overlay>,
}

struct Hook {
    events: Sender<Event>,
    taskbar_created: u32,
    tray: Rc<Cell<bool>>,
    overlay: Rc<Overlay>,
}

fn handle(window: &gpui::Window) -> io::Result<HWND> {
    let handle =
        HasWindowHandle::window_handle(window).map_err(|e| io::Error::other(e.to_string()))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win) => Ok(win.hwnd.get() as HWND),
        _ => Err(io::Error::other("Expected a Windows window")),
    }
}

fn pin(hwnd: HWND, pinned: bool) -> io::Result<()> {
    let order = if pinned { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    if unsafe { SetWindowPos(hwnd, order, 0, 0, 0, 0, flags) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl Desktop {
    pub fn attach_settings(&self, window: &gpui::Window) -> io::Result<()> {
        let settings = handle(window)?;
        // An owned window stays above the HUD even if Explorer reorders the taskbar.
        unsafe {
            SetWindowLongPtrW(settings, GWLP_HWNDPARENT, self.hwnd as isize);
            if GetWindow(settings, GW_OWNER) != self.hwnd {
                return Err(io::Error::last_os_error());
            }
            if SetWindowSubclass(settings, Some(window_proc), 1, 0) == 0 {
                return Err(io::Error::other("Could not attach settings window events"));
            }
        }
        Ok(())
    }

    pub fn new(window: &gpui::Window) -> io::Result<(Self, Receiver<Event>)> {
        let hwnd = handle(window)?;
        let (events, receiver) = async_channel::unbounded();
        let tray = Rc::new(Cell::new(false));
        let overlay = Rc::new(Overlay::default());
        let hook = Box::new(Hook {
            events,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            tray: tray.clone(),
            overlay: overlay.clone(),
        });
        // The subclass owns this allocation until WM_NCDESTROY.
        let data = Box::into_raw(hook);
        unsafe {
            if SetWindowSubclass(hwnd, Some(window_proc), 1, data as usize) == 0 {
                drop(Box::from_raw(data));
                return Err(io::Error::other("Could not attach HudClock window events"));
            }
            // Windows 11 draws a thin outline even without a native title bar.
            let color = DWMWA_COLOR_NONE;
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&raw const color).cast(),
                size_of::<u32>() as u32,
            );
            let modifiers = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
            let hotkey = RegisterHotKey(hwnd, HOTKEY, modifiers, VK_C.into()) != 0;
            Ok((
                Self {
                    hwnd,
                    hotkey,
                    tray,
                    overlay,
                },
                receiver,
            ))
        }
    }

    pub fn hotkey_available(&self) -> bool {
        self.hotkey
    }

    pub fn is_fitted(&self) -> bool {
        self.overlay.active()
    }

    pub fn fit(&self, layout: Option<(Size<DevicePixels>, DevicePixels)>) {
        self.overlay.request(self.hwnd, layout);
    }

    pub fn move_clock(&self, center: Point<DevicePixels>) -> bool {
        self.overlay.move_to(self.hwnd, center)
    }

    pub fn tray_available(&self) -> bool {
        self.tray.get()
    }

    pub fn set_pinned(&self, pinned: bool) -> io::Result<()> {
        pin(self.hwnd, pinned)
    }

    pub fn set_visibility(
        &mut self,
        hide_taskbar: bool,
        show_tray: bool,
        click_through: bool,
    ) -> io::Result<()> {
        if show_tray && !self.tray_available() {
            self.tray.set(tray_icon(self.hwnd, NIM_ADD));
        }
        let can_restore = self.hotkey_available() || (show_tray && self.tray_available());
        unsafe {
            let old = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            if old == 0 {
                return Err(io::Error::last_os_error());
            }
            let new = visibility_style(old, hide_taskbar, click_through, can_restore)?;
            if old != new {
                // Explorer notices taskbar style changes when the window is shown.
                let reshow = (old ^ new) & WS_EX_APPWINDOW != 0 && IsWindowVisible(self.hwnd) != 0;
                if reshow {
                    ShowWindow(self.hwnd, SW_HIDE);
                }
                let previous = SetWindowLongW(self.hwnd, GWL_EXSTYLE, new as i32);
                let error = (previous == 0).then(io::Error::last_os_error);
                if reshow {
                    // Showing synchronously re-enters GPUI's draw callback.
                    ShowWindowAsync(self.hwnd, SW_SHOWNA);
                }
                if let Some(error) = error {
                    return Err(error);
                }
            }
        }
        // Keep the recovery icon until we have successfully disabled click-through.
        if !show_tray && self.tray.replace(false) {
            tray_icon(self.hwnd, NIM_DELETE);
        }
        Ok(())
    }
}

fn visibility_style(
    old: u32,
    hide_taskbar: bool,
    click_through: bool,
    can_restore: bool,
) -> io::Result<u32> {
    if click_through && !can_restore {
        return Err(io::Error::other(
            "Ctrl+Shift+C is unavailable. Enable the tray icon to exit click-through.",
        ));
    }
    let passthrough = WS_EX_TRANSPARENT | WS_EX_LAYERED;
    let mut style = old & !(WS_EX_TOOLWINDOW | WS_EX_APPWINDOW | passthrough);
    style |= if hide_taskbar && can_restore {
        WS_EX_TOOLWINDOW
    } else {
        WS_EX_APPWINDOW
    };
    if click_through {
        style |= passthrough;
    }
    Ok(style)
}

impl Drop for Desktop {
    fn drop(&mut self) {
        if self.hotkey {
            unsafe { UnregisterHotKey(self.hwnd, HOTKEY) };
        }
        if self.tray.replace(false) {
            tray_icon(self.hwnd, NIM_DELETE);
        }
    }
}

fn tray_icon(hwnd: HWND, action: NOTIFY_ICON_MESSAGE) -> bool {
    let mut info = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    // GPUI registers its window class with icon resource 1 from our executable.
    unsafe {
        info.hIcon = GetClassLongPtrW(hwnd, GCLP_HICON) as HICON;
        if info.hIcon.is_null() {
            info.hIcon = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
        }
        for (out, ch) in info
            .szTip
            .iter_mut()
            .zip("HudClock — Show clock".encode_utf16())
        {
            *out = ch;
        }
        Shell_NotifyIconW(action, &info) != 0
    }
}

fn tray_menu(hwnd: HWND) -> Option<Event> {
    unsafe {
        let mut point = POINT::default();
        if GetCursorPos(&mut point) == 0 {
            return None;
        }
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        AppendMenuW(menu, MF_STRING, 1, w!("Show clock"));
        AppendMenuW(menu, MF_STRING, 2, w!("Settings"));
        let active = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
        let check = if active { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(menu, MF_STRING | check, 3, w!("Click-through"));
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, 4, w!("Quit HudClock"));
        SetForegroundWindow(hwnd);
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
        let command = TrackPopupMenu(menu, flags, point.x, point.y, 0, hwnd, ptr::null());
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match command {
            1 => Some(Event::Restore),
            2 => Some(Event::Settings),
            3 => Some(Event::ToggleClickThrough),
            4 => Some(Event::Quit),
            _ => None,
        }
    }
}

fn on_grip(hwnd: HWND, position: LPARAM) -> bool {
    let mut point = POINT {
        x: position as i16 as i32,
        y: (position >> 16) as i16 as i32,
    };
    let mut rect = RECT::default();
    unsafe {
        let grip = (16 * GetDpiForWindow(hwnd) / 96) as i32;
        IsZoomed(hwnd) == 0
            && ScreenToClient(hwnd, &mut point) != 0
            && GetClientRect(hwnd, &mut rect) != 0
            && point.x >= rect.right - grip
            && point.y >= rect.bottom - grip
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // Windows calls this on the owning UI thread. A modal tray menu can pump nested messages.
    unsafe {
        if msg == WM_DESTROY {
            // Release UI Automation's references while the window handle is still valid.
            UiaReturnRawElementProvider(hwnd, 0, 0, ptr::null_mut());
        }
        if data == 0 {
            return DefSubclassProc(hwnd, msg, w, l);
        }
        let hook = &*(data as *const Hook);
        match msg {
            FIT => {
                if let Err(err) = hook.overlay.apply(hwnd) {
                    eprintln!("Could not resize the HUD: {err}");
                }
            }
            WM_NCCALCSIZE if hook.overlay.active() => return 0,
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(window_proc), id);
                let hook = Box::from_raw(data as *mut Hook);
                if hook.tray.replace(false) {
                    tray_icon(hwnd, NIM_DELETE);
                }
                return DefSubclassProc(hwnd, msg, w, l);
            }
            WM_NCHITTEST if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 => {
                return HTTRANSPARENT as LRESULT;
            }
            WM_NCHITTEST if hook.overlay.active() => return HTCLIENT as LRESULT,
            WM_NCHITTEST if on_grip(hwnd, l) => return HTBOTTOMRIGHT as LRESULT,
            WM_SETTINGCHANGE => {
                let _ = hook.events.try_send(Event::MotionChanged);
                return DefSubclassProc(hwnd, msg, w, l);
            }
            WM_HOTKEY if w == HOTKEY as usize => {
                let event = if IsIconic(hwnd) != 0 {
                    Event::Restore
                } else {
                    Event::ToggleClickThrough
                };
                let _ = hook.events.try_send(event);
            }
            TRAY => {
                let events = hook.events.clone();
                let event = match l as u32 {
                    WM_LBUTTONUP => Some(Event::Restore),
                    WM_RBUTTONUP => tray_menu(hwnd),
                    _ => None,
                };
                if let Some(event) = event {
                    let _ = events.try_send(event);
                }
            }
            _ if msg != 0 && msg == hook.taskbar_created && hook.tray.get() => {
                let tray = hook.tray.clone();
                let events = hook.events.clone();
                if !tray_icon(hwnd, NIM_ADD) {
                    tray.set(false);
                    let _ = events.try_send(Event::Restore);
                }
            }
            _ => return DefSubclassProc(hwnd, msg, w, l),
        }
        0
    }
}

#[test]
fn click_through_needs_a_recovery_path_and_preserves_composition() {
    let normal = WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST;
    assert!(visibility_style(normal, true, true, false).is_err());
    let overlay = visibility_style(normal, true, true, true).unwrap();
    assert_eq!(overlay & WS_EX_APPWINDOW, 0);
    assert_ne!(overlay & WS_EX_TRANSPARENT, 0);
    // Losing the tray and hotkey must still allow returning to a visible window.
    assert_eq!(
        visibility_style(overlay, true, false, false).unwrap(),
        normal
    );
}
