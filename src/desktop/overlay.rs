use std::{cell::Cell, io, ptr};

use gpui::{DevicePixels, Point, Size};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::{
        Dwm::*,
        Gdi::{
            ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromPoint, OffsetRect,
        },
    },
    UI::WindowsAndMessaging::*,
};

use super::FIT;

#[derive(Clone, Copy)]
struct NormalWindow {
    center: POINT,
    bounds: RECT,
    maximized: Option<WINDOWPLACEMENT>,
}

impl NormalWindow {
    fn capture(hwnd: HWND) -> io::Result<Self> {
        unsafe {
            let mut bounds = RECT::default();
            let mut client = RECT::default();
            if GetWindowRect(hwnd, &mut bounds) == 0 || GetClientRect(hwnd, &mut client) == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut center = POINT {
                x: client.right / 2,
                y: client.bottom / 2,
            };
            if ClientToScreen(hwnd, &mut center) == 0 {
                return Err(io::Error::last_os_error());
            }
            let maximized = if IsZoomed(hwnd) != 0 {
                let mut placement = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                if GetWindowPlacement(hwnd, &mut placement) == 0 {
                    return Err(io::Error::last_os_error());
                }
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                Some(placement)
            } else {
                None
            };
            Ok(Self {
                center,
                bounds,
                maximized,
            })
        }
    }

    fn move_to(&mut self, center: POINT) {
        unsafe {
            OffsetRect(
                &mut self.bounds,
                center.x - self.center.x,
                center.y - self.center.y,
            );
        }
        self.center = center;
    }

    fn restore_bounds(self) -> RECT {
        unsafe {
            // A compact clock fits much closer to a screen edge than its toolbar does.
            let monitor = MonitorFromPoint(self.center, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                return keep_visible(self.bounds, info.rcWork);
            }
        }
        self.bounds
    }
}

fn keep_visible(mut rect: RECT, work: RECT) -> RECT {
    let dx = (work.left - rect.left).max((work.right - rect.right).min(0));
    let dy = (work.top - rect.top).max((work.bottom - rect.bottom).min(0));
    unsafe { OffsetRect(&mut rect, dx, dy) };
    rect
}

#[derive(Clone, Copy, PartialEq)]
struct Fit {
    width: i32,
    height: i32,
    clock_height: i32,
}

impl Fit {
    fn bounds(self, center: POINT) -> RECT {
        let left = center.x - self.width / 2;
        // Keep the clock in place as the reminder underneath disappears.
        let top = center.y - self.clock_height / 2;
        RECT {
            left,
            top,
            right: left + self.width,
            bottom: top + self.height,
        }
    }
}

#[derive(Default)]
pub(super) struct Overlay {
    normal: Cell<Option<NormalWindow>>,
    target: Cell<Option<Fit>>,
}

impl Overlay {
    pub fn active(&self) -> bool {
        self.normal.get().is_some()
    }

    pub fn request(&self, hwnd: HWND, layout: Option<(Size<DevicePixels>, DevicePixels)>) {
        let target = layout.map(|(s, clock_height)| Fit {
            width: s.width.0.max(1),
            height: s.height.0.max(1),
            clock_height: clock_height.0,
        });
        if self.target.get() != target && queue_fit(hwnd) {
            self.target.set(target);
        }
    }

    pub fn move_to(&self, hwnd: HWND, center: Point<DevicePixels>) -> bool {
        let Some(mut normal) = self.normal.get() else {
            return false;
        };
        let (x, y) = (center.x.0, center.y.0);
        if (x, y) == (normal.center.x, normal.center.y) || !queue_fit(hwnd) {
            return false;
        }
        normal.move_to(POINT { x, y });
        self.normal.set(Some(normal));
        true
    }

    pub fn apply(&self, hwnd: HWND) -> io::Result<()> {
        unsafe {
            let rect = if let Some(target) = self.target.get() {
                let normal = if let Some(normal) = self.normal.get() {
                    normal
                } else {
                    let normal = NormalWindow::capture(hwnd)?;
                    self.normal.set(Some(normal));
                    set_frame(hwnd, DWMNCRP_DISABLED);
                    normal
                };
                target.bounds(normal.center)
            } else if let Some(normal) = self.normal.take() {
                set_frame(hwnd, DWMNCRP_USEWINDOWSTYLE);
                if let Some(placement) = normal.maximized {
                    if SetWindowPlacement(hwnd, &placement) == 0 {
                        return Err(io::Error::last_os_error());
                    }
                    return Ok(());
                }
                normal.restore_bounds()
            } else {
                return Ok(());
            };
            if SetWindowPos(
                hwnd,
                ptr::null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                // DefWindowProc otherwise reserves space for the native caption buttons.
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOSENDCHANGING,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}

// SetWindowPos sends synchronous events. Wait until GPUI finishes handling input or painting.
fn queue_fit(hwnd: HWND) -> bool {
    if unsafe { PostMessageW(hwnd, FIT, 0, 0) } == 0 {
        eprintln!("Could not queue HUD layout: {}", io::Error::last_os_error());
        return false;
    }
    true
}

fn set_frame(hwnd: HWND, policy: DWMNCRENDERINGPOLICY) {
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY as u32,
            (&raw const policy).cast(),
            size_of_val(&policy) as u32,
        );
    }
}

#[test]
fn dragging_moves_the_clock_and_preserves_the_size_of_the_restored_window() {
    let mut normal = NormalWindow {
        center: POINT { x: 200, y: 100 },
        bounds: RECT {
            left: 20,
            top: 10,
            right: 380,
            bottom: 190,
        },
        maximized: None,
    };
    normal.move_to(POINT { x: 800, y: 350 });
    normal.move_to(POINT { x: -80, y: 40 });
    let clock = Fit {
        width: 125,
        height: 51,
        clock_height: 51,
    }
    .bounds(normal.center);
    assert_eq!((clock.left, clock.top), (-142, 15));
    assert_eq!((normal.bounds.left, normal.bounds.top), (-260, -50));

    let screen = RECT {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1080,
    };
    let restored = keep_visible(normal.bounds, screen);
    assert_eq!((restored.left, restored.top), (-360, 0));
    assert_eq!((restored.right, restored.bottom), (0, 180));
}

#[test]
fn fitted_clock_keeps_its_center_when_the_reminder_expires() {
    let center = POINT { x: -240, y: 150 };
    let with_notice = Fit {
        width: 200,
        height: 80,
        clock_height: 40,
    }
    .bounds(center);
    let clock = Fit {
        width: 84,
        height: 40,
        clock_height: 40,
    }
    .bounds(center);
    assert_eq!(with_notice.top, clock.top);
    assert_eq!((clock.left, clock.top), (-282, 130));
    assert_eq!(
        (clock.right - clock.left, clock.bottom - clock.top),
        (84, 40)
    );
    assert_eq!(with_notice.bottom - clock.bottom, 40);
}
