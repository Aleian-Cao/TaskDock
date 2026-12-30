#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::iter;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    const WS_EX_NOACTIVATE: isize = 0x0800_0000;

    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    const HWND_TOPMOST: isize = -1;
    const SW_SHOWNOACTIVATE: i32 = 4;
    const SW_SHOWNORMAL: i32 = 1;
    const SW_RESTORE: i32 = 9;

    const ERROR_ALREADY_EXISTS: u32 = 183;

    // SHQueryUserNotificationState values
    const QUNS_BUSY: i32 = 2;
    const QUNS_RUNNING_D3D_FULL_SCREEN: i32 = 3;
    const QUNS_PRESENTATION_MODE: i32 = 4;

    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(
            lp_mutex_attributes: *mut c_void,
            b_initial_owner: i32,
            lp_name: *const u16,
        ) -> *mut c_void;
        fn GetLastError() -> u32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> *mut c_void;
        fn GetWindowRect(hwnd: *mut c_void, lp_rect: *mut RECT) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetClassNameW(hwnd: *mut c_void, lp_class_name: *mut u16, n_max_count: i32) -> i32;
        fn GetSystemMetrics(n_index: i32) -> i32;
        fn IsWindowVisible(hwnd: *mut c_void) -> i32;
        fn ShowWindow(hwnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn GetWindowLongPtrW(hwnd: *mut c_void, n_index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: *mut c_void, n_index: i32, dw_new_long: isize) -> isize;
        fn SetWindowPos(
            hwnd: *mut c_void,
            hwnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHQueryUserNotificationState(pquns: *mut i32) -> i32;
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(iter::once(0)).collect()
    }

    fn path_to_wide_null(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain(iter::once(0)).collect()
    }

    pub struct SingleInstanceGuard {
        handle: *mut c_void,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
            }
        }
    }

    pub fn acquire_single_instance(mutex_name: &str, existing_window_title: &str) -> Option<SingleInstanceGuard> {
        let name = to_wide_null(mutex_name);
        let handle = unsafe { CreateMutexW(ptr::null_mut(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Some(SingleInstanceGuard { handle });
        }
        let err = unsafe { GetLastError() };
        if err == ERROR_ALREADY_EXISTS {
            let title = to_wide_null(existing_window_title);
            let hwnd = unsafe { FindWindowW(ptr::null(), title.as_ptr()) };
            if !hwnd.is_null() {
                unsafe {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
            }
            unsafe {
                CloseHandle(handle);
            }
            return None;
        }
        Some(SingleInstanceGuard { handle })
    }

    pub fn get_taskbar_rect() -> Option<(i32, i32, i32, i32)> {
        let class_name = to_wide_null("Shell_TrayWnd");
        let hwnd = unsafe { FindWindowW(class_name.as_ptr(), ptr::null()) };
        if hwnd.is_null() {
            return None;
        }
        let mut rect = RECT::default();
        let ok = unsafe { GetWindowRect(hwnd, &mut rect) };
        if ok != 0 && rect.right > rect.left && rect.bottom > rect.top {
            Some((rect.left, rect.top, rect.right, rect.bottom))
        } else {
            None
        }
    }

    pub fn apply_pill_noactivate_styles(hwnd_raw: *mut c_void) {
        if hwnd_raw.is_null() {
            return;
        }
        unsafe {
            let ex_style = GetWindowLongPtrW(hwnd_raw, GWL_EXSTYLE);
            let desired = ex_style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            if desired != ex_style {
                SetWindowLongPtrW(hwnd_raw, GWL_EXSTYLE, desired);
            }
            SetWindowPos(
                hwnd_raw,
                HWND_TOPMOST as *mut c_void,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    pub fn keep_pill_topmost(hwnd_raw: *mut c_void) {
        if hwnd_raw.is_null() {
            return;
        }
        unsafe {
            SetWindowPos(
                hwnd_raw,
                HWND_TOPMOST as *mut c_void,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn show_pill_noactivate(hwnd_raw: *mut c_void) {
        if hwnd_raw.is_null() {
            return;
        }
        unsafe {
            let ex_style = GetWindowLongPtrW(hwnd_raw, GWL_EXSTYLE);
            let desired = ex_style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            if desired != ex_style {
                SetWindowLongPtrW(hwnd_raw, GWL_EXSTYLE, desired);
            }
            ShowWindow(hwnd_raw, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd_raw,
                HWND_TOPMOST as *mut c_void,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn is_fullscreen_active(ignore_hwnds: &[isize]) -> bool {
        unsafe {
            let mut state: i32 = 0;
            if SHQueryUserNotificationState(&mut state) == 0
                && matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
            {
                return true;
            }

            let fg = GetForegroundWindow();
            if fg.is_null() || IsWindowVisible(fg) == 0 {
                return false;
            }
            let fg_val = fg as isize;
            if ignore_hwnds.contains(&fg_val) {
                return false;
            }

            let mut cls_buf = [0u16; 128];
            let len = GetClassNameW(fg, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
            if len > 0 {
                let cls = String::from_utf16_lossy(&cls_buf[..len as usize]);
                if matches!(
                    cls.as_str(),
                    "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "Progman"
                        | "WorkerW"
                        | "TaskListThumbnailWnd"
                        | "Windows.UI.Core.CoreWindow"
                        | "TopLevelWindowForOverflowXamlIsland"
                ) {
                    return false;
                }
            }

            let mut rect = RECT::default();
            if GetWindowRect(fg, &mut rect) == 0 {
                return false;
            }
            let scr_w = GetSystemMetrics(SM_CXSCREEN);
            let scr_h = GetSystemMetrics(SM_CYSCREEN);
            // Covers entire primary screen (e.g. Chrome F11, PowerPoint slideshow, RDP fullscreen).
            rect.left <= 0 && rect.top <= 0 && rect.right >= scr_w && rect.bottom >= scr_h
        }
    }

    pub fn shell_open_path(path: &Path) -> Result<(), String> {
        let verb = to_wide_null("open");
        let target = path_to_wide_null(path);
        let rc = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if rc > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecuteW failed (code {rc})"))
        }
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
pub struct SingleInstanceGuard;

#[cfg(not(windows))]
pub fn acquire_single_instance(_m: &str, _t: &str) -> Option<SingleInstanceGuard> {
    Some(SingleInstanceGuard)
}
#[cfg(not(windows))]
pub fn get_taskbar_rect() -> Option<(i32, i32, i32, i32)> {
    None
}
#[cfg(not(windows))]
pub fn apply_pill_noactivate_styles(_hwnd: *mut std::ffi::c_void) {}
#[cfg(not(windows))]
pub fn keep_pill_topmost(_hwnd: *mut std::ffi::c_void) {}
#[cfg(not(windows))]
pub fn show_pill_noactivate(_hwnd: *mut std::ffi::c_void) {}
#[cfg(not(windows))]
pub fn is_fullscreen_active(_ignore: &[isize]) -> bool {
    false
}
#[cfg(not(windows))]
pub fn shell_open_path(_path: &std::path::Path) -> Result<(), String> {
    Err("Only supported on Windows.".into())
}

