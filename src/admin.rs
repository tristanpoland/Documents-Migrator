use crate::win32::*;
use std::path::Path;

pub fn is_admin() -> bool {
    unsafe {
        let h_process = GetCurrentProcess();
        let mut h_token: HANDLE = 0;
        if OpenProcessToken(h_process, TOKEN_QUERY, &mut h_token) == 0 {
            return false;
        }
        let mut elevation: DWORD = 0;
        let mut ret_len: DWORD = 0;
        let ok = GetTokenInformation(
            h_token, TOKEN_ELEVATION,
            &mut elevation as *mut _ as PVOID,
            std::mem::size_of::<DWORD>() as DWORD,
            &mut ret_len,
        );
        CloseHandle(h_token);
        ok != 0 && elevation != 0
    }
}

pub fn runas(exe_path: &Path, args: &[String]) {
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
    let wide_path = w(&exe_path.to_string_lossy());
    let wide_args = w(&args.join(" "));
    let wide_verb = w("runas");
    unsafe {
        ShellExecuteW(0, wide_verb.as_ptr(), wide_path.as_ptr(),
            wide_args.as_ptr(), std::ptr::null(), SW_SHOW);
    }
}
