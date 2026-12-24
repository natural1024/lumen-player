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
    use windows_sys::Win32::Graphics::Gdi::{
        GetStockObject, BLACK_BRUSH, HBRUSH, CreateSolidBrush, CreatePen, DeleteObject,
        SelectObject, Rectangle, BeginPaint, EndPaint, PAINTSTRUCT, InvalidateRect, UpdateWindow,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, MoveWindow,
        RegisterClassW, SetWindowPos, SetParent, CS_HREDRAW, CS_VREDRAW, GWL_STYLE,
        HWND_BOTTOM, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
        WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
        SetWindowLongPtrW, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        ShowWindow, WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_PAINT, WM_APP, PostMessageW,
        SW_RESTORE, SW_SHOW, GetCursorPos, GetWindowRect,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE};
    use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Foundation::GetLastError;

    const CLASS_NAME: &[u16] = &encode_utf16_const("LumenVideoHost");
    // 「回到播放器」按钮自己的窗口类
    const BTN_CLASS_NAME: &[u16] = &encode_utf16_const("LumenPipBtn");

    // 按钮点击后 PostMessage 投递的自定义退出消息。用 PostMessage 而非在
    // WM_LBUTTONDOWN 内同步销毁窗口，避免「在自己的窗口过程里 DestroyWindow
    // 自己」造成的死锁（表现为应用程序无响应）。
    const PIP_EXIT_MSG: u32 = WM_APP + 1;

    // 画中画「回到播放器」按钮的状态（host_proc / btn_proc 是静态回调，需全局共享）。
    // 字段：按钮 HWND、视频子窗口 HWND（画中画浮窗）、主窗口 HWND（恢复目标）。
    static PIP_BUTTON: std::sync::Mutex<Option<(usize, usize, usize)>> = std::sync::Mutex::new(None);

    // 全局 AppHandle，用于在原生按钮点击退出画中画时 emit 事件通知前端。
    // 由 set_pip 命令在进入画中画时注册。
    static APP_HANDLE: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

    /// 注册 AppHandle（供 set_pip 命令调用，用于画中画退出事件回传）。
    pub fn set_app_handle(app: tauri::AppHandle) {
        let _ = APP_HANDLE.set(app);
    }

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

    /// 构造 COLORREF（0x00BBGGRR）。windows-sys 未导出 RGB 宏，这里手写。
    #[inline]
    fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    /// 「回到播放器」按钮自己的窗口过程。
    /// 按钮是独立顶层置顶窗口（父窗口为 NULL），因此它不会被 mpv 的 D3D
    /// 渲染覆盖，鼠标事件也能可靠到达。
    unsafe extern "system" fn btn_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            // 用 WM_LBUTTONDOWN 触发点击：PostMessage 投递退出消息后立即返回，
            // 避免在窗口过程里同步 DestroyWindow 自己导致死锁。
            WM_LBUTTONDOWN => {
                let _ = PostMessageW(hwnd, PIP_EXIT_MSG, 0, 0);
            }
            // 退出画中画：此时消息循环已离开 WM_LBUTTONDOWN 处理栈，可安全销毁自己。
            PIP_EXIT_MSG => {
                exit_pip_from_button();
            }
            // 鼠标移入按钮 → 高亮（视觉反馈）
            WM_MOUSEMOVE => {
                let mut tme: TRACKMOUSEEVENT = std::mem::zeroed();
                tme.cbSize = std::mem::size_of::<TRACKMOUSEEVENT>() as u32;
                tme.dwFlags = TME_LEAVE;
                tme.hwndTrack = hwnd;
                let _ = TrackMouseEvent(&mut tme);
                let _ = InvalidateRect(hwnd, ptr::null(), 1);
            }
            WM_MOUSELEAVE => {
                let _ = InvalidateRect(hwnd, ptr::null(), 1);
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                if !dc.is_null() {
                    let hovered = is_cursor_over(hwnd);
                    let bg = if hovered { rgb(64, 64, 96) } else { rgb(28, 28, 44) };
                    let border = rgb(120, 120, 180);
                    let fill = rgb(230, 230, 245);
                    let mut rc: RECT = std::mem::zeroed();
                    GetClientRect(hwnd, &mut rc);
                    let brush = CreateSolidBrush(bg);
                    let pen = CreatePen(0, 1, border);
                    let old_brush = SelectObject(dc, brush as _);
                    let old_pen = SelectObject(dc, pen as _);
                    let _ = Rectangle(dc, rc.left, rc.top, rc.right, rc.bottom);

                    // 自绘画中画 icon：左上大窗口（带圆角的矩形框）+ 右下小窗
                    let w = rc.right - rc.left;
                    let h = rc.bottom - rc.top;
                    // 主窗（左上，占约 60%）
                    let mw = (w as f32 * 0.62) as i32;
                    let mh = (h as f32 * 0.62) as i32;
                    let mx = rc.left + (w as f32 * 0.10) as i32;
                    let my = rc.top + (h as f32 * 0.12) as i32;
                    let fill_brush = CreateSolidBrush(fill);
                    let old_fill = SelectObject(dc, fill_brush as _);
                    let _ = Rectangle(dc, mx, my, mx + mw, my + mh);
                    // 右下小窗（叠加）
                    let sx = mx + mw / 2;
                    let sy = my + mh / 2;
                    let sw = mw * 3 / 4;
                    let sh = mh * 3 / 4;
                    let _ = Rectangle(dc, sx, sy, sx + sw, sy + sh);
                    SelectObject(dc, old_fill);
                    DeleteObject(fill_brush as _);

                    SelectObject(dc, old_brush);
                    SelectObject(dc, old_pen);
                    DeleteObject(brush as _);
                    DeleteObject(pen as _);
                    EndPaint(hwnd, &ps);
                }
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    /// 从「回到播放器」按钮触发退出画中画：恢复主窗口、销毁按钮、emit 事件。
    fn exit_pip_from_button() {
        // 先取出 (child, main) 值并释放锁，再调用 exit_pip_inner——
        // 因为 exit_pip_inner 内部也会 lock PIP_BUTTON（Mutex 不可重入），
        // 若这里持有锁再调用会导致死锁（页面卡死）。
        let (child, main) = {
            let guard = PIP_BUTTON.lock().unwrap();
            match *guard {
                Some((_, child, main)) => (child, main),
                None => return,
            }
        };
        let _ = unsafe { ShowWindow(to_hwnd(main), SW_RESTORE) };
        unsafe { exit_pip_inner(to_hwnd(child), to_hwnd(main)) };
        if let Some(app) = APP_HANDLE.get() {
            use tauri::Emitter;
            let _ = app.emit("pip-exited", ());
        }
    }

    /// 判断鼠标是否悬停在 `hwnd` 上（用于按钮 hover 高亮）。
    fn is_cursor_over(hwnd: HWND) -> bool {
        unsafe {
            let mut pt: POINT = std::mem::zeroed();
            if GetCursorPos(&mut pt) == 0 {
                return false;
            }
            let mut rc: RECT = std::mem::zeroed();
            if GetWindowRect(hwnd, &mut rc) == 0 {
                return false;
            }
            pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom
        }
    }

    unsafe extern "system" fn host_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // 视频子窗口（mpv 渲染）本身不再承载按钮交互，所有按钮逻辑移交给
        // 独立顶层按钮窗口（btn_proc）。这里只做兜底的默认处理。
        let _ = (hwnd, wparam, lparam);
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

    /// 进入画中画：把视频子窗口从父窗口脱离，改为置顶浮窗，放到屏幕右下角，
    /// 并在浮窗右下角创建一个独立的顶层「回到播放器」按钮窗口。
    pub fn enter_pip(child: usize, parent: usize) {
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

            // 创建独立顶层按钮窗口（父窗口为 NULL，常驻显示，不受 mpv 渲染影响）
            let btn = create_pip_button(x, y, w, h, child_hwnd);
            *PIP_BUTTON.lock().unwrap() = Some((btn, child, parent));
        }
    }

    /// 退出画中画：销毁按钮，把视频子窗口重新嵌入父窗口，恢复为子窗口铺满。
    pub fn exit_pip(child: usize, parent: usize) {
        unsafe {
            exit_pip_inner(to_hwnd(child), to_hwnd(parent));
        }
    }

    /// 退出画中画的真正实现（供 exit_pip 与按钮点击共用）。
    unsafe fn exit_pip_inner(child_hwnd: HWND, parent_hwnd: HWND) {
        // 销毁按钮并清空全局状态
        if let Ok(mut guard) = PIP_BUTTON.lock() {
            if let Some((btn, _, _)) = *guard {
                let _ = DestroyWindow(to_hwnd(btn));
            }
            *guard = None;
        }
        let _ = SetParent(child_hwnd, parent_hwnd);
        let style = WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN;
        let _ = SetWindowLongPtrW(child_hwnd, GWL_STYLE, style as isize);
        let (w, h) = client_size(parent_hwnd as usize);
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

    /// 创建「回到播放器」按钮窗口。
    /// 用 owner 关系：`WS_POPUP` + hWndParent = 视频浮窗，构成 owned top-level
    /// 窗口，它始终显示在 owner（视频浮窗）之上，且不占用 owner 的客户区，
    /// 因此不会被 mpv 的 D3D 渲染覆盖，点击也能可靠命中。
    unsafe fn create_pip_button(
        pip_x: i32,
        pip_y: i32,
        pip_w: i32,
        pip_h: i32,
        owner: HWND,
    ) -> usize {
        let instance = GetModuleHandleW(ptr::null()) as HINSTANCE;

        // 注册按钮自己的窗口类（一次性）
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.style = CS_HREDRAW | CS_VREDRAW;
        wc.lpfnWndProc = Some(btn_proc);
        wc.hInstance = instance;
        wc.hbrBackground = GetStockObject(BLACK_BRUSH as i32) as HBRUSH;
        wc.lpszClassName = BTN_CLASS_NAME.as_ptr();
        let _ = RegisterClassW(&wc);

        // 按钮尺寸与位置：浮窗右下角内缩（画中画 icon，小方块按钮）
        let bw = 44i32;
        let bh = 32i32;
        let bx = pip_x + pip_w - bw - 8;
        let by = pip_y + pip_h - bh - 8;

        let btn = CreateWindowExW(
            0,
            BTN_CLASS_NAME.as_ptr(),
            ptr::null(),
            WS_POPUP | WS_VISIBLE,
            bx,
            by,
            bw,
            bh,
            owner, // owner = 视频浮窗 → owned 窗口，始终在 owner 之上
            ptr::null_mut(),
            instance,
            ptr::null_mut(),
        );

        if !btn.is_null() {
            // 置顶 + 强制显示 + 重绘
            let _ = SetWindowPos(btn, HWND_TOPMOST, bx, by, bw, bh, SWP_SHOWWINDOW);
            let _ = ShowWindow(btn, SW_SHOW);
            let _ = UpdateWindow(btn);
        } else {
            eprintln!(
                "[pip] CreateWindowExW for button failed, GetLastError={}",
                GetLastError()
            );
        }
        btn as usize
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
    pub fn enter_pip(_child: usize, _parent: usize) {}
    pub fn exit_pip(_child: usize, _parent: usize) {}
    pub fn set_app_handle(_app: tauri::AppHandle) {}
}

pub use win::{client_size, create_host, destroy_host, resize_host, sync_size, enter_pip, exit_pip, set_app_handle};
