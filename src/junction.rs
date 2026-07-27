use crate::win32::*;
use std::mem;
use std::path::Path;
use std::process::Command;

fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

#[repr(C)]
struct ReparseBuf {
    reparse_tag: u32,
    reparse_data_length: u16,
    reserved: u16,
    substitute_name_offset: u16,
    substitute_name_length: u16,
    print_name_offset: u16,
    print_name_length: u16,
    path_buffer: [u16; 512],
}

pub fn is_junction(path: &Path) -> bool {
    let wide = w(&path.to_string_lossy());
    unsafe {
        let attrs = GetFileAttributesW(wide.as_ptr());
        if attrs == 0xFFFFFFFF || (attrs & FILE_ATTRIBUTE_REPARSE_POINT) == 0 {
            return false;
        }
        let h = CreateFileW(wide.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null_mut(), OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, 0);
        if h == INVALID_HANDLE_VALUE { return false; }
        let mut buf = ReparseBuf {
            reparse_tag: 0, reparse_data_length: 0, reserved: 0,
            substitute_name_offset: 0, substitute_name_length: 0,
            print_name_offset: 0, print_name_length: 0,
            path_buffer: [0u16; 512],
        };
        let mut ret: DWORD = 0;
        let ok = DeviceIoControl(h, FSCTL_GET_REPARSE_POINT,
            std::ptr::null(), 0, &mut buf as *mut _ as PVOID,
            mem::size_of::<ReparseBuf>() as DWORD, &mut ret, std::ptr::null_mut());
        CloseHandle(h);
        ok != 0 && ret >= 8 && buf.reparse_tag == IO_REPARSE_TAG_MOUNT_POINT
    }
}

pub fn junction_target(path: &Path) -> Option<String> {
    let wide = w(&path.to_string_lossy());
    unsafe {
        let h = CreateFileW(wide.as_ptr(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null_mut(), OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, 0);
        if h == INVALID_HANDLE_VALUE { return None; }
        let mut buf = ReparseBuf {
            reparse_tag: 0, reparse_data_length: 0, reserved: 0,
            substitute_name_offset: 0, substitute_name_length: 0,
            print_name_offset: 0, print_name_length: 0,
            path_buffer: [0u16; 512],
        };
        let mut ret: DWORD = 0;
        let ok = DeviceIoControl(h, FSCTL_GET_REPARSE_POINT,
            std::ptr::null(), 0, &mut buf as *mut _ as PVOID,
            mem::size_of::<ReparseBuf>() as DWORD, &mut ret, std::ptr::null_mut());
        CloseHandle(h);
        if ok == 0 || ret < 8 || buf.reparse_tag != IO_REPARSE_TAG_MOUNT_POINT {
            return None;
        }
        let so = buf.substitute_name_offset as usize;
        let sl = buf.substitute_name_length as usize;
        if sl == 0 || so + sl > buf.path_buffer.len() * 2 { return None; }
        let slice = &buf.path_buffer[so / 2..(so + sl) / 2];
        let s = String::from_utf16_lossy(slice);
        if s.starts_with("\\??\\") { Some(s[4..].to_string()) } else { Some(s) }
    }
}

pub fn remove_junction(path: &Path) {
    let _ = Command::new("cmd")
        .args(&["/c", "rmdir", path.to_str().unwrap_or("")])
        .output();
}

pub fn create_junction(path: &Path, target: &Path) {
    let _ = Command::new("cmd")
        .args(&["/c", "mklink", "/J", path.to_str().unwrap_or(""), target.to_str().unwrap_or("")])
        .output();
}

pub fn schedule_rename(src: &Path, dst: &Path) {
    let src_wide = w(&src.to_string_lossy());
    let dst_wide = w(&dst.to_string_lossy());
    unsafe {
        MoveFileExW(src_wide.as_ptr(), dst_wide.as_ptr(), MOVEFILE_DELAY_UNTIL_REBOOT);
    }
}
