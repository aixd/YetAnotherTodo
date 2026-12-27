use crate::dock::Rect;
use glium::winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    monitor::MonitorHandle,
    window::Window,
};

pub fn bounds(window: &Window) -> Option<Rect> {
    let pos = window.outer_position().ok()?;
    let size = window.outer_size();
    Some(Rect {
        x: pos.x,
        y: pos.y,
        w: size.width as i32,
        h: size.height as i32,
    })
}

fn monitor_rect(monitor: &MonitorHandle) -> Rect {
    let pos = monitor.position();
    let size = monitor.size();
    Rect {
        x: pos.x,
        y: pos.y,
        w: size.width as i32,
        h: size.height as i32,
    }
}

pub fn area(window: &Window, follow_pointer: bool) -> Option<(Rect, f64)> {
    let monitor = if follow_pointer {
        pointer().and_then(|(point, _)| {
            window
                .available_monitors()
                .find(|monitor| monitor_rect(monitor).contains(point))
        })
    } else {
        None
    }
    .or_else(|| window.current_monitor())
    .or_else(|| window.primary_monitor())?;
    let rect = work_area(&monitor).unwrap_or_else(|| monitor_rect(&monitor));
    Some((rect, monitor.scale_factor()))
}

pub fn place(window: &Window, rect: Rect) {
    #[cfg(target_os = "windows")]
    {
        use glium::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        };
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(raw) = handle.as_raw()
        {
            // SAFETY: the winit window owns this HWND on the event-loop thread.
            // Update position and size in one operation to keep the far edge still.
            if unsafe {
                SetWindowPos(
                    raw.hwnd.get() as _,
                    std::ptr::null_mut(),
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            } != 0
            {
                return;
            }
        }
    }
    let _ = window.request_inner_size(PhysicalSize::new(rect.w as u32, rect.h as u32));
    window.set_outer_position(PhysicalPosition::new(rect.x, rect.y));
}

#[cfg(target_os = "windows")]
fn work_area(monitor: &MonitorHandle) -> Option<Rect> {
    use glium::winit::platform::windows::MonitorHandleExtWindows;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
    // SAFETY: MONITORINFO is plain integer data. The API expects its byte size.
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of_val(&info) as u32;
    // SAFETY: the current monitor handle comes from winit and info is writable.
    if unsafe { GetMonitorInfoW(monitor.hmonitor() as _, &mut info) } == 0 {
        return None;
    }
    let r = info.rcWork;
    Some(Rect {
        x: r.left,
        y: r.top,
        w: r.right - r.left,
        h: r.bottom - r.top,
    })
}

#[cfg(target_os = "windows")]
pub fn pointer() -> Option<((i32, i32), bool)> {
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON},
            WindowsAndMessaging::GetCursorPos,
        },
    };
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: GetCursorPos receives a writable POINT. The high bit reports a held button.
    unsafe {
        (GetCursorPos(&mut p) != 0).then(|| ((p.x, p.y), GetAsyncKeyState(VK_LBUTTON.into()) < 0))
    }
}

#[cfg(target_os = "linux")]
fn x11<T>(
    query: impl FnOnce(&x11rb::rust_connection::RustConnection, u32) -> Option<T>,
) -> Option<T> {
    use x11rb::{connection::Connection, rust_connection::RustConnection};
    thread_local! {
        static X11: Option<(RustConnection, usize)> = x11rb::connect(None).ok();
    }
    X11.with(|connection| {
        let (connection, screen) = connection.as_ref()?;
        query(connection, connection.setup().roots[*screen].root)
    })
}

#[cfg(target_os = "linux")]
pub fn pointer() -> Option<((i32, i32), bool)> {
    use x11rb::protocol::xproto::{ConnectionExt, KeyButMask};
    x11(|conn, root| {
        let p = conn.query_pointer(root).ok()?.reply().ok()?;
        Some((
            (p.root_x.into(), p.root_y.into()),
            p.mask.contains(KeyButMask::BUTTON1),
        ))
    })
}

#[cfg(target_os = "linux")]
fn work_area(monitor: &MonitorHandle) -> Option<Rect> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
    x11(|conn, root| {
        let property = |name: &[u8], offset, count| {
            let atom = conn.intern_atom(true, name).ok()?.reply().ok()?.atom;
            conn.get_property(false, root, atom, AtomEnum::CARDINAL, offset, count)
                .ok()?
                .reply()
                .ok()
        };
        let index = property(b"_NET_CURRENT_DESKTOP", 0, 1)?.value32()?.next()?;
        let work = property(b"_NET_WORKAREA", index.checked_mul(4)?, 4)?;
        let mut numbers = work.value32()?;
        let m = monitor_rect(monitor);
        let (left, top) = (numbers.next()? as i32, numbers.next()? as i32);
        let (x, y) = (m.x.max(left), m.y.max(top));
        let w = (left + numbers.next()? as i32).min(m.x + m.w) - x;
        let h = (top + numbers.next()? as i32).min(m.y + m.h) - y;
        (w > 0 && h > 0).then_some(Rect { x, y, w, h })
    })
}

#[cfg(target_os = "macos")]
fn work_area(monitor: &MonitorHandle) -> Option<Rect> {
    use glium::winit::platform::macos::MonitorHandleExtMacOS;
    use objc2_app_kit::NSScreen;
    // SAFETY: winit returns the monitor's NSScreen on the main thread.
    let screen = unsafe { &*monitor.ns_screen()?.cast::<NSScreen>() };
    let full = screen.frame();
    let work = screen.visibleFrame();
    let scale = screen.backingScaleFactor();
    let origin = monitor.position();
    Some(Rect {
        x: origin.x + ((work.origin.x - full.origin.x) * scale).round() as i32,
        y: origin.y
            + ((full.origin.y + full.size.height - work.origin.y - work.size.height) * scale)
                .round() as i32,
        w: (work.size.width * scale).round() as i32,
        h: (work.size.height * scale).round() as i32,
    })
}

#[cfg(target_os = "macos")]
pub fn pointer() -> Option<((i32, i32), bool)> {
    use objc2_app_kit::{NSEvent, NSScreen};
    let screens = NSScreen::screens(objc2_foundation::MainThreadMarker::new()?);
    let primary = screens.first()?.frame();
    // SAFETY: both queries run on the application main thread.
    let (p, down) = unsafe {
        (
            NSEvent::mouseLocation(),
            NSEvent::pressedMouseButtons() & 1 != 0,
        )
    };
    for screen in screens.iter() {
        let f = screen.frame();
        if (f.origin.x..f.origin.x + f.size.width).contains(&p.x)
            && (f.origin.y..f.origin.y + f.size.height).contains(&p.y)
        {
            let s = screen.backingScaleFactor();
            return Some((
                ((p.x * s) as i32, ((primary.size.height - p.y) * s) as i32),
                down,
            ));
        }
    }
    None
}
