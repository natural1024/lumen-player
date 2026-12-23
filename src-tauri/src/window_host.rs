//! Windows-specific window hosting helpers for embedding the mpv video
//! surface inside the Tauri window.
//!
//! The correct embed approach (verified): create a Win32 *child* window
//! (`WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN`) inside the top-level Tauri
//! window, push it to the bottom of the z-order, and pass that child HWND to
//! mpv via `--wid`. mpv then renders natively into that child window while the
//! transparent WebView2 floats above it drawing only the UI.
//!
//! Passing the top-level window HWND directly to `--wid` fails with mpv's
//! `unable to create window!` because the top-level window's client area is
//! already occupied by wry's own `WRY_WEBVIEW` child window.

#[cfg(target_os = "windows")]
mod win {
    use std::ptr;

    use windows_sys::Win32::Foundation::{HWND, HINSTANCE, LRESULT, LPARAM, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, MoveWindow,
        RegisterClassW, SetWindowPos, SetParent, CS_HREDRAW, CS_VREDRAW, GWL_STYLE,
        HWND_BOTTOM, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
        WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
        SetWindowLongPtrW, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
    };

    const CLASS_NAME: &[u16] = &encode_utf16_const("LumenVideoHost");

    const fn encode_utf16_const(s: &str) -> [u16; 16] {
        // const-friendly UTF-16 encode for the short, ASCII class name.
        let b = s.as_bytes();
        let mut out = [0u16; 16];
        let mut i = 0;
        while i < b.len() && i < 15 {
            out[i] = b[i] as u16;
            i += 1;
        }
        out[i] = 0;
        out
    }

    #[inline]
    fn to_hwnd(hwnd: usize) -> HWND {
        hwnd as HWND
    }

    unsafe extern "system" fn host_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    /// Create the video host child window inside `parent` (the top-level Tauri
    /// window HWND). Returns the child HWND. Must be called on the main thread.
    pub fn create_host(parent: usize, w: i32, h: i32) -> usize {
        unsafe {
            let parent_hwnd = to_hwnd(parent);
            let instance = GetModuleHandleW(ptr::null()) as HINSTANCE;

            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.style = CS_HREDRAW | CS_VREDRAW;
            wc.lpfnWndProc = Some(host_proc);
            wc.hInstance = instance;
            wc.hbrBackground = GetStockObject(BLACK_BRUSH as i32) as HBRUSH;
            wc.lpszClassName = CLASS_NAME.as_ptr();
            // RegisterClassW returns 0 if already registered — ignore.
            let _ = RegisterClassW(&wc);

            let child = CreateWindowExW(
                0,
                CLASS_NAME.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0,
                0,
                w,
                h,
                parent_hwnd,
                ptr::null_mut(),
                instance,
                ptr::null_mut(),
            );

            if child.is_null() {
                return 0;
            }

            // Push to the bottom of the z-order so the WebView2 sits on top.
            let _ = SetWindowPos(
                child,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );

            child as usize
        }
    }

    /// Resize the host child window to the given physical pixel rect.
    pub fn resize_host(child: usize, x: i32, y: i32, w: i32, h: i32) {
        unsafe {
            let _ = MoveWindow(to_hwnd(child), x, y, w, h, 1);
        }
    }

    /// Destroy the host child window (shutdown).
    pub fn destroy_host(child: usize) {
        if child != 0 {
            unsafe {
                let _ = DestroyWindow(to_hwnd(child));
            }
        }
    }

    /// Get the client-area size of `parent` in physical pixels.
    pub fn client_size(parent: usize) -> (i32, i32) {
        unsafe {
            let mut rc: RECT = std::mem::zeroed();
            if GetClientRect(to_hwnd(parent), &mut rc) != 0 {
                (rc.right - rc.left, rc.bottom - rc.top)
            } else {
                (0, 0)
            }
        }
    }

    /// Resize the host child window to match the parent's current client area.
    pub fn sync_size(parent: usize, child: usize) {
        let (w, h) = client_size(parent);
        if w > 0 && h > 0 {
            resize_host(child, 0, 0, w, h);
        }
    }

    /// 进入画中画：把视频子窗口从父窗口脱离，改为置顶浮窗，放到屏幕右下角。
    pub fn enter_pip(child: usize) {
        unsafe {
            let child_hwnd = to_hwnd(child);
            // 脱离父窗口：SetParent(NULL) 使其成为顶层窗口
            let _ = SetParent(child_hwnd, std::ptr::null_mut());
            // 改成弹窗 + 可缩边框 + 置顶
            let style = WS_POPUP | WS_VISIBLE | WS_THICKFRAME | WS_CLIPCHILDREN;
            let _ = SetWindowLongPtrW(child_hwnd, GWL_STYLE, style as isize);
            let (sw, sh) = screen_size();
            let w = 384;
            let h = 216;
            let x = sw - w - 24;
            let y = sh - h - 48;
            let _ = SetWindowPos(
                child_hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_SHOWWINDOW,
            );
        }
    }

    /// 退出画中画：把视频子窗口重新嵌入父窗口，恢复为子窗口铺满。
    pub fn exit_pip(child: usize, parent: usize) {
        unsafe {
            let child_hwnd = to_hwnd(child);
            let parent_hwnd = to_hwnd(parent);
            let _ = SetParent(child_hwnd, parent_hwnd);
            let style = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN;
            let _ = SetWindowLongPtrW(child_hwnd, GWL_STYLE, style as isize);
            let (w, h) = client_size(parent);
            let _ = SetWindowPos(
                child_hwnd,
                HWND_BOTTOM,
                0,
                0,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    fn screen_size() -> (i32, i32) {
        unsafe {
            (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod win {
    pub fn create_host(_parent: usize, _w: i32, _h: i32) -> usize {
        0
    }
    pub fn resize_host(_child: usize, _x: i32, _y: i32, _w: i32, _h: i32) {}
    pub fn destroy_host(_child: usize) {}
    pub fn client_size(_parent: usize) -> (i32, i32) {
        (0, 0)
    }
    pub fn sync_size(_parent: usize, _child: usize) {}
    pub fn enter_pip(_child: usize) {}
    pub fn exit_pip(_child: usize, _parent: usize) {}
}

pub use win::{client_size, create_host, destroy_host, resize_host, sync_size, enter_pip, exit_pip};
