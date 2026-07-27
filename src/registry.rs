use crate::win32::*;

const USER_SK: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
const LEGACY_SK: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";
const VN: &str = "Personal";

fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

pub fn read_shell_folder() -> Option<String> {
    read_reg(HKEY_CURRENT_USER, USER_SK, VN)
}

pub fn read_shell_folder_legacy() -> Option<String> {
    read_reg(HKEY_CURRENT_USER, LEGACY_SK, VN)
}

pub fn write_shell_folder(path: &str) {
    write_reg(HKEY_CURRENT_USER, USER_SK, VN, path, REG_EXPAND_SZ);
    write_reg(HKEY_CURRENT_USER, LEGACY_SK, VN, path, REG_EXPAND_SZ);
}

fn read_reg(hkey: HKEY, subkey: &str, value: &str) -> Option<String> {
    let sk = w(subkey);
    let vn = w(value);
    unsafe {
        let mut hk: HKEY = 0;
        if RegOpenKeyExW(hkey, sk.as_ptr(), 0, KEY_READ, &mut hk) != 0 {
            return None;
        }
        let mut typ: DWORD = 0;
        let mut size: DWORD = 0;
        let ret = RegQueryValueExW(hk, vn.as_ptr(), std::ptr::null_mut(),
            &mut typ, std::ptr::null_mut(), &mut size);
        if ret != 0 || size == 0 { RegCloseKey(hk); return None; }
        let mut data = vec![0u8; size as usize];
        let ret = RegQueryValueExW(hk, vn.as_ptr(), std::ptr::null_mut(),
            &mut typ, data.as_mut_ptr(), &mut size);
        RegCloseKey(hk);
        if ret != 0 { return None; }
        if typ == REG_SZ || typ == REG_EXPAND_SZ {
            let wide: &[u16] = std::slice::from_raw_parts(
                data.as_ptr() as *const u16, data.len() / 2);
            Some(String::from_utf16_lossy(wide).trim_end_matches('\0').to_string())
        } else { None }
    }
}

fn write_reg(hkey: HKEY, subkey: &str, value: &str, data: &str, regtype: DWORD) -> bool {
    let sk = w(subkey);
    let vn = w(value);
    let wdata = w(data);
    unsafe {
        let mut hk: HKEY = 0;
        if RegOpenKeyExW(hkey, sk.as_ptr(), 0, KEY_WRITE, &mut hk) != 0 {
            return false;
        }
        let bytes = (wdata.len() * 2) as DWORD;
        let ret = RegSetValueExW(hk, vn.as_ptr(), 0, regtype,
            wdata.as_ptr() as *const u8, bytes);
        RegCloseKey(hk);
        ret == 0
    }
}
