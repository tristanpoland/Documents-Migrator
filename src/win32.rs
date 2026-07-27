// ── Raw Win32 FFI (no windows crate) ────────────────────────────
// All the low-level bindings needed by the other modules.

#![allow(non_camel_case_types, dead_code)]

pub type BOOL = i32;
pub type HANDLE = isize;
pub type HKEY = isize;
pub type DWORD = u32;
pub type LSTATUS = i32;
pub type LPCWSTR = *const u16;
pub type LPWSTR = *mut u16;
pub type PVOID = *mut std::ffi::c_void;
pub type LPCVOID = *const std::ffi::c_void;
pub type LPDWORD = *mut u32;

pub const HKEY_CURRENT_USER: HKEY = 0x80000001 as HKEY;
pub const KEY_READ: DWORD = 0x20019;
pub const KEY_WRITE: DWORD = 0x20006;
pub const REG_SZ: DWORD = 1;
pub const REG_EXPAND_SZ: DWORD = 2;
pub const TOKEN_QUERY: DWORD = 0x0008;
pub const TOKEN_ELEVATION: DWORD = 20;
pub const DRIVE_FIXED: DWORD = 3;
pub const INVALID_HANDLE_VALUE: HANDLE = -1;
pub const FILE_ATTRIBUTE_REPARSE_POINT: DWORD = 0x400;
pub const FILE_FLAG_OPEN_REPARSE_POINT: DWORD = 0x00200000;
pub const FILE_FLAG_BACKUP_SEMANTICS: DWORD = 0x02000000;
pub const GENERIC_READ: DWORD = 0x80000000;
pub const FILE_SHARE_READ: DWORD = 1;
pub const FILE_SHARE_WRITE: DWORD = 2;
pub const OPEN_EXISTING: DWORD = 3;
pub const MOVEFILE_DELAY_UNTIL_REBOOT: DWORD = 4;
pub const SW_SHOW: i32 = 5;
pub const FSCTL_GET_REPARSE_POINT: DWORD = 0x900A8;
pub const IO_REPARSE_TAG_MOUNT_POINT: DWORD = 0xA0000003;

#[repr(C)]
pub struct WIN32_FIND_DATAW {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: [u8; 8],
    pub ftLastAccessTime: [u8; 8],
    pub ftLastWriteTime: [u8; 8],
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [u16; 260],
    pub cAlternateFileName: [u16; 14],
}

// kernel32
#[link(name = "kernel32")]
extern "system" {
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn GetModuleFileNameW(hModule: HANDLE, lpFilename: LPWSTR, nSize: DWORD) -> DWORD;
    pub fn GetDriveTypeW(lpRootPathName: LPCWSTR) -> DWORD;
    pub fn GetDiskFreeSpaceExW(lpDirectoryName: LPCWSTR, lpFreeBytesAvailable: *mut u64,
        lpTotalNumberOfBytes: *mut u64, lpTotalNumberOfFreeBytes: *mut u64) -> BOOL;
    pub fn FindFirstFileW(lpFileName: LPCWSTR, lpFindFileData: *mut WIN32_FIND_DATAW) -> HANDLE;
    pub fn FindNextFileW(hFindFile: HANDLE, lpFindFileData: *mut WIN32_FIND_DATAW) -> BOOL;
    pub fn FindClose(hFindFile: HANDLE) -> BOOL;
    pub fn GetFileAttributesW(lpFileName: LPCWSTR) -> DWORD;
    pub fn CreateFileW(lpFileName: LPCWSTR, dwDesiredAccess: DWORD, dwShareMode: DWORD,
        lpSecurityAttributes: PVOID, dwCreationDisposition: DWORD,
        dwFlagsAndAttributes: DWORD, hTemplateFile: HANDLE) -> HANDLE;
    pub fn DeviceIoControl(hDevice: HANDLE, dwIoControlCode: DWORD, lpInBuffer: LPCVOID,
        nInBufferSize: DWORD, lpOutBuffer: PVOID, nOutBufferSize: DWORD,
        lpBytesReturned: LPDWORD, lpOverlapped: PVOID) -> BOOL;
    pub fn MoveFileExW(lpExistingFileName: LPCWSTR, lpNewFileName: LPCWSTR, dwFlags: DWORD) -> BOOL;
}

// advapi32
#[link(name = "advapi32")]
extern "system" {
    pub fn OpenProcessToken(hProcess: HANDLE, DesiredAccess: DWORD, TokenHandle: *mut HANDLE) -> BOOL;
    pub fn GetTokenInformation(hToken: HANDLE, TokenInformationClass: DWORD, TokenInformation: PVOID,
        TokenInformationLength: DWORD, ReturnLength: LPDWORD) -> BOOL;
    pub fn RegOpenKeyExW(hKey: HKEY, lpSubKey: LPCWSTR, ulOptions: DWORD, samDesired: DWORD, phkResult: *mut HKEY) -> LSTATUS;
    pub fn RegQueryValueExW(hKey: HKEY, lpValueName: LPCWSTR, lpReserved: PVOID, lpType: *mut DWORD,
        lpData: *mut u8, lpcbData: LPDWORD) -> LSTATUS;
    pub fn RegSetValueExW(hKey: HKEY, lpValueName: LPCWSTR, Reserved: DWORD, dwType: DWORD,
        lpData: *const u8, cbData: DWORD) -> LSTATUS;
    pub fn RegCloseKey(hKey: HKEY) -> LSTATUS;
}

// shell32
#[link(name = "shell32")]
extern "system" {
    pub fn ShellExecuteW(hwnd: isize, lpOperation: LPCWSTR, lpFile: LPCWSTR,
        lpParameters: LPCWSTR, lpDirectory: LPCWSTR, nShowCmd: i32) -> isize;
}
