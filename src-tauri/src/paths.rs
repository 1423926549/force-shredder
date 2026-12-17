use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN,
    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ATTRIBUTE_SYSTEM, INVALID_FILE_ATTRIBUTES,
};

pub fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn strip_extended_prefix(path: &str) -> String {
    let trimmed = path.trim();
    if let Some(rest) = trimmed.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn to_extended_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy().replace('/', "\\");
    if raw.starts_with(r"\\?\") {
        return PathBuf::from(raw);
    }
    if let Some(unc_rest) = raw.strip_prefix(r"\\") {
        return PathBuf::from(format!(r"\\?\UNC\{unc_rest}"));
    }
    PathBuf::from(format!(r"\\?\{raw}"))
}

#[cfg(windows)]
pub fn get_attributes(path: &Path) -> Option<u32> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        None
    } else {
        Some(attrs)
    }
}

#[cfg(windows)]
pub fn is_reparse_point(path: &Path) -> bool {
    get_attributes(path)
        .map(|attrs| (attrs & FILE_ATTRIBUTE_REPARSE_POINT.0) != 0)
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn is_directory_attr(attrs: u32) -> bool {
    (attrs & FILE_ATTRIBUTE_DIRECTORY.0) != 0
}

#[cfg(windows)]
pub fn clear_readonly_system_hidden(path: &Path) -> Result<(), String> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        let err = std::io::Error::last_os_error();
        if err.raw_os_error() == Some(ERROR_FILE_NOT_FOUND.0 as i32) {
            return Ok(());
        }
        return Err(format!("读取属性失败: {err}"));
    }
    let restricted = FILE_ATTRIBUTE_READONLY.0 | FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0;
    if (attrs & restricted) == 0 {
        return Ok(());
    }
    let cleaned = attrs & !restricted;
    let target_attrs = if cleaned == 0 {
        FILE_ATTRIBUTE_NORMAL.0
    } else {
        cleaned
    };
    let ok = unsafe {
        SetFileAttributesW(
            PCWSTR(wide.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(target_attrs),
        )
    };
    if ok.is_ok() {
        Ok(())
    } else {
        Err(format!("清除文件属性失败: {}", std::io::Error::last_os_error()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_path_handles_local_unc_and_long() {
        assert_eq!(
            to_extended_path(Path::new(r"C:\Users\he142\Desktop\outputs")),
            PathBuf::from(r"\\?\C:\Users\he142\Desktop\outputs")
        );
        assert_eq!(
            to_extended_path(Path::new(r"\\server\share\dir")),
            PathBuf::from(r"\\?\UNC\server\share\dir")
        );
        assert_eq!(
            to_extended_path(Path::new(r"\\?\D:\already\extended")),
            PathBuf::from(r"\\?\D:\already\extended")
        );
        let long_seg = "a".repeat(280);
        let long_path = format!(r"C:\tmp\{long_seg}\file.txt");
        assert!(to_extended_path(Path::new(&long_path))
            .to_string_lossy()
            .starts_with(r"\\?\C:\tmp\"));
    }
}
