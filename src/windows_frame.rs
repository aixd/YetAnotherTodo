use glium::winit::{
    dpi::PhysicalSize,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::{
        Dwm::{DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY, DwmSetWindowAttribute},
        Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn},
    },
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

fn hwnd(window: &Window) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as _),
        _ => None,
    }
}

// winit implements undecorated windows through WM_NCCALCSIZE. It still sets
// caption styles on every show/level change, which exposes the system buttons
// through the transparent client area. Filter those styles before DWM sees them.
fn frameless(index: i32, style: u32) -> u32 {
    match index {
        GWL_STYLE => {
            (style | WS_POPUP)
                & !(WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME)
        }
        GWL_EXSTYLE => style & !(WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE),
        _ => style,
    }
}

unsafe extern "system" fn frame_proc(
    window: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // Suppress the fallback one-pixel non-client border, including activation
    // changes. Still send WM_NCACTIVATE through winit for focus bookkeeping.
    if msg == WM_NCPAINT {
        return 0;
    }
    let lp = if msg == WM_NCACTIVATE { -1 } else { lp };
    if msg == WM_STYLECHANGING {
        // SAFETY: WM_STYLECHANGING supplies a writable STYLESTRUCT for this call.
        let change = unsafe { &mut *(lp as *mut STYLESTRUCT) };
        change.styleNew = frameless(wp as i32, change.styleNew);
        return 0;
    }
    // SAFETY: pass the original callback arguments through on the window thread.
    unsafe {
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(window, Some(frame_proc), id);
        }
        DefSubclassProc(window, msg, wp, lp)
    }
}

pub(super) fn install(window: &Window) -> super::Result<()> {
    let handle = hwnd(window).ok_or("Missing Windows window handle")?;
    // SAFETY: winit owns this HWND on this thread. The subclass holds no
    // references and removes itself on destruction.
    unsafe {
        if SetWindowSubclass(handle, Some(frame_proc), 1, 0) == 0 {
            return Err("Failed to configure the Windows glass frame".into());
        }
        for index in [GWL_STYLE, GWL_EXSTYLE] {
            let style = GetWindowLongW(handle, index) as u32;
            SetWindowLongW(handle, index, frameless(index, style) as i32);
        }
        SetWindowPos(
            handle,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
        // The shader supplies the only visible edge. Extending the Windows
        // frame through the client area also paints the transparent corners.
        let policy = DWMNCRP_DISABLED;
        DwmSetWindowAttribute(
            handle,
            DWMWA_NCRENDERING_POLICY as u32,
            std::ptr::from_ref(&policy).cast(),
            std::mem::size_of_val(&policy) as u32,
        );
    }
    clip(window, window.inner_size());
    Ok(())
}

pub(super) fn clip(window: &Window, size: PhysicalSize<u32>) {
    let Some(handle) = hwnd(window) else { return };
    if size.width == 0 || size.height == 0 {
        return;
    }
    // Match the hit region to the shader's physical outline, including the
    // pill-shaped tab when its short side is smaller than the normal diameter.
    let diameter = super::corner_diameter(size.width, size.height, window.scale_factor());
    // SAFETY: on success the OS owns the region. On failure we must release it.
    unsafe {
        let region = CreateRoundRectRgn(
            0,
            0,
            size.width as i32 + 1,
            size.height as i32 + 1,
            diameter,
            diameter,
        );
        if !region.is_null() && SetWindowRgn(handle, region, 1) == 0 {
            DeleteObject(region);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_updates_keep_visibility_flags_without_system_chrome() {
        let retained = WS_VISIBLE | WS_DISABLED | WS_CLIPSIBLINGS;
        let native = WS_OVERLAPPEDWINDOW | retained;
        let stripped = frameless(GWL_STYLE, native);
        assert_eq!(stripped, WS_POPUP | retained);
        assert_eq!(frameless(GWL_STYLE, stripped), stripped);
        let extended = WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_TOPMOST;
        assert_eq!(frameless(GWL_EXSTYLE, extended), WS_EX_TOPMOST);
    }
}
