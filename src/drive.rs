use crate::win32::*;
use crate::io::read_line;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub letter: char,
    pub root: String,
    pub free_bytes: u64,
    pub item_count: u32,
}

fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

pub fn list_fixed_drives() -> Vec<DriveInfo> {
    let mut drives = Vec::new();
    for letter in b'C'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        let wide = w(&root);
        unsafe {
            let dtype = GetDriveTypeW(wide.as_ptr());
            if dtype != DRIVE_FIXED { continue; }
            let mut free: u64 = 0;
            let mut total: u64 = 0;
            if GetDiskFreeSpaceExW(wide.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) == 0 {
                continue;
            }
            let items = count_items(&root);
            drives.push(DriveInfo { letter: letter as char, root, free_bytes: free, item_count: items });
        }
    }
    drives
}

pub fn select_drive(drives: &[DriveInfo]) -> Option<&DriveInfo> {
    if drives.is_empty() { eprintln!("No fixed drives found."); return None; }
    if drives.len() == 1 {
        println!("Only one fixed drive found: {} ({} GB free)",
            drives[0].root, drives[0].free_bytes / (1024*1024*1024));
        return Some(&drives[0]);
    }
    println!("\nAvailable drives:");
    for (i, d) in drives.iter().enumerate() {
        let total = total_gb(&d.root);
        println!("  [{}] {}  {} GB free / {} GB total  ({} items)",
            i + 1, d.root, d.free_bytes / (1024*1024*1024), total, d.item_count);
    }
    loop {
        let input = read_line(&format!("\nSelect a drive number (1-{}): ", drives.len()));
        if let Ok(n) = input.parse::<usize>() {
            if n >= 1 && n <= drives.len() { return Some(&drives[n - 1]); }
        }
    }
}

pub fn top_level_names(path: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Ok(name) = entry.file_name().into_string() {
                let lower = name.to_lowercase();
                if lower != "system volume information" && lower != "$recycle.bin"
                    && lower != "recovery" && lower != "$winreagent"
                { names.push(name); }
            }
        }
    }
    names.sort();
    names
}

pub fn is_drive_root(path: &str) -> bool {
    let s = path.trim_end_matches('\\');
    s.len() == 2 && s.as_bytes().get(1) == Some(&b':')
}

fn count_items(root: &str) -> u32 {
    let mut count = 0u32;
    let search = format!("{}*", root);
    let wide = w(&search);
    unsafe {
        let mut wfd: WIN32_FIND_DATAW = std::mem::zeroed();
        let h = FindFirstFileW(wide.as_ptr(), &mut wfd);
        if h == INVALID_HANDLE_VALUE { return 0; }
        loop {
            let name = String::from_utf16_lossy(
                &wfd.cFileName[..wfd.cFileName.iter().position(|&c| c == 0).unwrap_or(260)]);
            let skip = name == "." || name == ".."
                || name.eq_ignore_ascii_case("System Volume Information")
                || name.eq_ignore_ascii_case("$Recycle.Bin")
                || name.eq_ignore_ascii_case("Recovery")
                || name.eq_ignore_ascii_case("$WinREAgent");
            if !skip { count += 1; }
            if FindNextFileW(h, &mut wfd) == 0 { break; }
        }
        FindClose(h);
    }
    count
}

fn total_gb(root: &str) -> u64 {
    let wide = w(root);
    unsafe {
        let mut total: u64 = 0;
        if GetDiskFreeSpaceExW(wide.as_ptr(), std::ptr::null_mut(), &mut total, std::ptr::null_mut()) != 0 {
            total / (1024 * 1024 * 1024)
        } else { 0 }
    }
}
