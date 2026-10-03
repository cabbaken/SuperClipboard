use crate::panel_layout::SideAnchor;

#[cfg(not(windows))]
pub(crate) fn editing_caret() -> Option<SideAnchor> {
    None
}

#[cfg(windows)]
pub(crate) fn editing_caret() -> Option<SideAnchor> {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::ClientToScreen,
        UI::{
            HiDpi::{
                GetWindowDpiAwarenessContext, LogicalToPhysicalPointForPerMonitorDPI,
                SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
            },
            WindowsAndMessaging::{
                GetForegroundWindow, GetGUIThreadInfo, IsWindowVisible, GUITHREADINFO,
                GUI_INMENUMODE, GUI_INMOVESIZE, GUI_POPUPMENUMODE, GUI_SYSTEMMENUMODE,
            },
        },
    };
    struct RestoreDpi(DPI_AWARENESS_CONTEXT);
    impl Drop for RestoreDpi {
        fn drop(&mut self) {
            // Restore the previous valid thread context even when conversion fails.
            unsafe {
                SetThreadDpiAwarenessContext(self.0);
            }
        }
    }
    // Query the foreground application's caret before the panel takes focus.
    // Check each HWND and conversion; unavailable carets fall back to the pointer.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null() {
            return None;
        }
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let gui_ok = GetGUIThreadInfo(0, &mut info);
        if gui_ok == 0
            || info.hwndActive != foreground
            || info.hwndFocus.is_null()
            || info.hwndCaret.is_null()
            || IsWindowVisible(info.hwndCaret) == 0
            || info.rcCaret.bottom <= info.rcCaret.top
            || info.flags
                & (GUI_INMENUMODE | GUI_INMOVESIZE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE)
                != 0
        {
            return None;
        }
        // rcCaret uses its owner's logical coordinates. Match that DPI context
        // for ClientToScreen, then convert to Tauri's physical screen coordinates.
        let owner_context = GetWindowDpiAwarenessContext(info.hwndCaret);
        if owner_context.is_null() {
            return None;
        }
        let previous = SetThreadDpiAwarenessContext(owner_context);
        if previous.is_null() {
            return None;
        }
        let _restore = RestoreDpi(previous);
        let mut top = POINT {
            x: info.rcCaret.left,
            y: info.rcCaret.top,
        };
        let mut bottom = POINT {
            x: info.rcCaret.left,
            y: info.rcCaret.bottom,
        };
        let top_screen = ClientToScreen(info.hwndCaret, &mut top);
        let bottom_screen = ClientToScreen(info.hwndCaret, &mut bottom);
        let top_physical = LogicalToPhysicalPointForPerMonitorDPI(info.hwndCaret, &mut top);
        let bottom_physical = LogicalToPhysicalPointForPerMonitorDPI(info.hwndCaret, &mut bottom);
        if top_screen == 0
            || bottom_screen == 0
            || top_physical == 0
            || bottom_physical == 0
            || GetForegroundWindow() != foreground
        {
            return None;
        }
        Some(SideAnchor {
            x: bottom.x,
            top: top.y,
            bottom: bottom.y,
        })
    }
}
