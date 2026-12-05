use std::{cell::RefCell, ffi::c_void, path::Path, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Dwm::*,
    System::{Registry::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn quote_arg(value: &str) -> String {
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for c in value.chars() {
        if c == '\\' {
            backslashes += 1;
            continue;
        }
        out.push_str(&"\\".repeat(if c == '\"' {
            backslashes * 2 + 1
        } else {
            backslashes
        }));
        out.push(c);
        backslashes = 0;
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('\"');
    out
}
thread_local! {
    static OLD:RefCell<WNDPROC>=const{RefCell::new(None)};
    static EVENTS:RefCell<Option<Box<dyn Fn(u32)>>>=const{RefCell::new(None)};
}
pub const GEOMETRY: u32 = 1;
pub const FRONT: u32 = 2;
pub const THEME: u32 = 3;
pub const INACTIVE: u32 = 4;
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_NCCALCSIZE && w != 0 {
        return 0;
    }
    if msg == WM_NCHITTEST {
        let mut r = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut r) };
        let x = (l as u16 as i16) as i32;
        let y = ((l >> 16) as u16 as i16) as i32;
        let left = x < r.left + 7;
        let right = x >= r.right - 7;
        let top = y < r.top + 7;
        let bottom = y >= r.bottom - 7;
        if left && top {
            return HTTOPLEFT as isize;
        }
        if right && top {
            return HTTOPRIGHT as isize;
        }
        if left && bottom {
            return HTBOTTOMLEFT as isize;
        }
        if right && bottom {
            return HTBOTTOMRIGHT as isize;
        }
        if left {
            return HTLEFT as isize;
        }
        if right {
            return HTRIGHT as isize;
        }
        if top {
            return HTTOP as isize;
        }
        if bottom {
            return HTBOTTOM as isize;
        }
    }
    let old = OLD.with(|p| *p.borrow());
    let result = unsafe { CallWindowProcW(old, hwnd, msg, w, l) };
    let event = match msg {
        WM_EXITSIZEMOVE => Some(GEOMETRY),
        WM_HOTKEY if w == 0x5442 => Some(FRONT),
        m if m == WM_APP + 0x42 => Some(FRONT),
        WM_SETTINGCHANGE => Some(THEME),
        WM_ACTIVATEAPP if w == 0 => Some(INACTIVE),
        _ => None,
    };
    if let Some(event) = event {
        EVENTS.with(|c| {
            if let Some(f) = c.borrow().as_ref() {
                f(event)
            }
        });
    }
    result
}
pub fn find() -> HWND {
    unsafe {
        let top = FindWindowW(std::ptr::null(), wide("Taskboard").as_ptr());
        if !top.is_null() {
            top
        } else {
            FindWindowExW(
                GetShellWindow(),
                null_mut(),
                std::ptr::null(),
                wide("Taskboard").as_ptr(),
            )
        }
    }
}
pub fn request_front() {
    unsafe {
        PostMessageW(find(), WM_APP + 0x42, 0, 0);
    }
}
pub fn own_window() -> HWND {
    unsafe extern "system" fn visit(hwnd: HWND, param: isize) -> i32 {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == GetCurrentProcessId() {
                let mut name = [0u16; 64];
                let n = GetWindowTextW(hwnd, name.as_mut_ptr(), 64);
                if String::from_utf16_lossy(&name[..n.max(0) as usize]) == "Taskboard" {
                    *(param as *mut HWND) = hwnd;
                    return 0;
                }
            }
            1
        }
    }
    let mut hwnd = null_mut();
    unsafe {
        EnumWindows(Some(visit), &mut hwnd as *mut _ as isize);
    }
    hwnd
}
pub fn install(hwnd: HWND, events: impl Fn(u32) + 'static) -> bool {
    unsafe {
        EVENTS.with(|c| *c.borrow_mut() = Some(Box::new(events)));
        let old = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc as *const () as isize);
        OLD.with(|p| {
            *p.borrow_mut() = Some(std::mem::transmute::<
                isize,
                unsafe extern "system" fn(HWND, u32, usize, isize) -> isize,
            >(old))
        });
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(
            hwnd,
            GWL_STYLE,
            style | WS_THICKFRAME as isize | WS_MINIMIZEBOX as isize,
        );
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
        let rounding = 2u32;
        DwmSetWindowAttribute(hwnd, 33, &rounding as *const _ as *const c_void, 4);
        RegisterHotKey(hwnd, 0x5442, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 0x54) != 0
    }
}
pub fn rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut r) } != 0 && unsafe { IsIconic(hwnd) } == 0 {
        Some(r)
    } else {
        None
    }
}
pub fn cursor_in_window(hwnd: HWND) -> Option<(f32, f32)> {
    let bounds = rect(hwnd)?;
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) } != 0 {
        Some(((p.x - bounds.left) as f32, (p.y - bounds.top) as f32))
    } else {
        None
    }
}
pub fn topmost(hwnd: HWND, yes: bool) {
    unsafe {
        SetWindowPos(
            hwnd,
            if yes { HWND_TOPMOST } else { HWND_NOTOPMOST },
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}
pub fn front(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
}
pub fn opacity(hwnd: HWND, value: i32) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if value < 100 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
            SetLayeredWindowAttributes(hwnd, 0, (value * 255 / 100) as u8, LWA_ALPHA);
        } else {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
        }
    }
}
pub fn system_dark() -> bool {
    unsafe {
        let mut value = 1u32;
        let mut size = 4u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut value as *mut _ as *mut c_void,
            &mut size,
        );
        value == 0
    }
}
pub fn startup(enabled: bool, exe: &Path, data: &Path) -> Result<(), String> {
    unsafe {
        let mut key = null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run").as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if status != 0 {
            return Err(format!(
                "Não foi possível alterar a inicialização do Windows (código {status})."
            ));
        }
        let value = wide("Taskboard");
        let result = if enabled {
            let command = wide(&format!(
                "{} --data-dir {}",
                quote_arg(&exe.display().to_string()),
                quote_arg(&data.display().to_string())
            ));
            RegSetValueExW(
                key,
                value.as_ptr(),
                0,
                REG_SZ,
                command.as_ptr() as *const u8,
                (command.len() * 2) as u32,
            )
        } else {
            let s = RegDeleteValueW(key, value.as_ptr());
            if s == 2 { 0 } else { s }
        };
        RegCloseKey(key);
        if result == 0 {
            Ok(())
        } else {
            Err(format!("Falha ao alterar inicialização (código {result})."))
        }
    }
}
pub struct Instance(HANDLE);
impl Instance {
    pub fn acquire(name: &str) -> Option<Self> {
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, wide(name).as_ptr());
            if h.is_null() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                None
            } else {
                Some(Self(h))
            }
        }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub fn error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            wide("Taskboard — atenção").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn set_desktop(hwnd: HWND, enabled: bool) -> Result<(), String> {
    unsafe {
        if hwnd.is_null() {
            return Err("A janela ainda está sendo criada.".into());
        }
        let current = GetParent(hwnd);
        if !enabled && current.is_null() {
            return Ok(());
        }
        let host = if enabled {
            let host = GetShellWindow();
            if host.is_null()
                || FindWindowExW(
                    host,
                    null_mut(),
                    wide("SHELLDLL_DefView").as_ptr(),
                    std::ptr::null(),
                )
                .is_null()
            {
                return Err("O Explorer não expôs um host de área de trabalho compatível (SHELLDLL_DefView).".into());
            }
            host
        } else {
            null_mut()
        };
        if current == host {
            return Ok(());
        }
        let r = rect(hwnd).ok_or("Não foi possível ler a posição da janela.")?;
        let old_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let new_style = if enabled {
            (old_style & !(WS_POPUP as isize)) | WS_CHILD as isize
        } else {
            (old_style & !(WS_CHILD as isize)) | WS_POPUP as isize
        };
        if enabled {
            topmost(hwnd, false);
            SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
        }
        SetLastError(0);
        let previous = SetParent(hwnd, host);
        let error = GetLastError();
        if previous.is_null() && error != 0 {
            SetWindowLongPtrW(hwnd, GWL_STYLE, old_style);
            return Err(format!(
                "O Windows recusou a integração com Explorer (SetParent, código {error})."
            ));
        }
        if !enabled {
            SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
        }
        let mut host_rect = RECT::default();
        if enabled {
            GetWindowRect(host, &mut host_rect);
        }
        SetWindowPos(
            hwnd,
            HWND_TOP,
            r.left - host_rect.left,
            r.top - host_rect.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
        if enabled && GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_CHILD as isize == 0 {
            return Err("A janela não se tornou filha do desktop.".into());
        }
        Ok(())
    }
}

pub fn desktop_diagnostic() -> String {
    unsafe extern "system" fn visit(hwnd: HWND, param: isize) -> i32 {
        unsafe {
            let mut class = [0u16; 256];
            let n = GetClassNameW(hwnd, class.as_mut_ptr(), 256);
            let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
            if class == "WorkerW" || class == "Progman" || class == "SHELLDLL_DefView" {
                let mut r = RECT::default();
                GetWindowRect(hwnd, &mut r);
                let line = format!(
                    "class={class} hwnd={:#x} parent={:#x} visible={} rect={},{},{},{}\n",
                    hwnd as usize,
                    GetParent(hwnd) as usize,
                    IsWindowVisible(hwnd),
                    r.left,
                    r.top,
                    r.right,
                    r.bottom
                );
                (&mut *(param as *mut String)).push_str(&line);
            }
            1
        }
    }
    let mut report =
        String::from("Explorer desktop hosts (Win32 EnumWindows / EnumChildWindows)\n");
    unsafe {
        EnumWindows(Some(visit), &mut report as *mut _ as isize);
        let shell = GetShellWindow();
        report.push_str(&format!("GetShellWindow={:#x}\n", shell as usize));
        if !shell.is_null() {
            EnumChildWindows(shell, Some(visit), &mut report as *mut _ as isize);
        }
    }
    report
}
