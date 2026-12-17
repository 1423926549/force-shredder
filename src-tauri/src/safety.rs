use std::collections::HashSet;
use std::path::Path;

use crate::paths::strip_extended_prefix;

pub fn normalize_for_compare(path: &str) -> String {
    let mut s = strip_extended_prefix(path).replace('/', "\\");
    // Collapse repeated backslashes while preserving leading UNC `\\`
    let is_unc = s.starts_with(r"\\");
    while s.contains(r"\\") {
        s = s.replace(r"\\", r"\");
    }
    if is_unc {
        s = format!(r"\{s}");
    }
    let lower = s.to_lowercase();
    if lower.len() == 3 && lower.as_bytes()[1] == b':' && lower.ends_with('\\') {
        return lower;
    }
    if lower.len() == 2 && lower.as_bytes()[1] == b':' {
        return format!(r"{lower}\");
    }
    lower.trim_end_matches('\\').to_string()
}

fn is_drive_root(norm: &str) -> bool {
    let b = norm.as_bytes();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

fn is_unc_share_root(norm: &str) -> bool {
    if !norm.starts_with(r"\\") {
        return false;
    }
    let parts: Vec<&str> = norm[2..].split('\\').filter(|p| !p.is_empty()).collect();
    parts.len() <= 2
}

fn is_ancestor_of(candidate: &str, critical: &str) -> bool {
    if candidate == critical {
        return true;
    }
    if is_drive_root(candidate) {
        return critical.starts_with(candidate);
    }
    critical.starts_with(&format!(r"{candidate}\"))
}

pub fn check_protected_path(path: &str) -> Option<String> {
    let raw = path.trim();
    if raw.is_empty() {
        return Some("路径为空".to_string());
    }
    let norm = normalize_for_compare(raw);
    if norm.len() < 3 {
        return Some("无效的路径格式".to_string());
    }
    if is_drive_root(&norm) {
        return Some("禁止删除磁盘根目录".to_string());
    }
    if is_unc_share_root(&norm) {
        return Some("禁止删除网络共享根目录".to_string());
    }

    let system_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| format!(r"{system_drive}\Windows"));
    let sys_root_norm = normalize_for_compare(&system_root);
    let sys_temp_norm = normalize_for_compare(&format!(r"{system_root}\Temp"));

    if norm == sys_root_norm
        || (norm.starts_with(&format!(r"{sys_root_norm}\"))
            && norm != sys_temp_norm
            && !norm.starts_with(&format!(r"{sys_temp_norm}\")))
    {
        return Some("受保护的 Windows 系统目录（允许清理 Windows\\Temp 内部文件）".to_string());
    }

    let mut protected_exact: Vec<(String, &'static str)> = vec![
        (normalize_for_compare(&format!(r"{system_drive}\Program Files")), "受保护的系统程序目录 (Program Files)"),
        (normalize_for_compare(&format!(r"{system_drive}\Program Files (x86)")), "受保护的系统程序目录 (Program Files x86)"),
        (normalize_for_compare(&format!(r"{system_drive}\ProgramData")), "受保护的 ProgramData 根目录"),
        (normalize_for_compare(&format!(r"{system_drive}\Users")), "受保护的用户总目录 (Users)"),
        (normalize_for_compare(&format!(r"{system_drive}\Recovery")), "受保护的 Windows 恢复分区目录"),
        (normalize_for_compare(&format!(r"{system_drive}\$Recycle.Bin")), "受保护的回收站系统目录"),
        (normalize_for_compare(&format!(r"{system_drive}\System Volume Information")), "受保护的卷信息系统目录"),
        (normalize_for_compare(&format!(r"{system_drive}\PerfLogs")), "受保护的系统日志目录"),
        (normalize_for_compare(&format!(r"{system_drive}\EFI")), "受保护的 EFI 引导目录"),
    ];

    for (var_name, label) in [
        ("USERPROFILE", "受保护的当前用户主目录"),
        ("APPDATA", "受保护的 Roaming AppData 根目录"),
        ("LOCALAPPDATA", "受保护的 Local AppData 根目录"),
    ] {
        if let Ok(val) = std::env::var(var_name) {
            if !val.trim().is_empty() {
                protected_exact.push((normalize_for_compare(&val), label));
            }
        }
    }

    if let Ok(profile) = std::env::var("USERPROFILE") {
        for (sub, label) in [
            ("Desktop", "受保护的桌面根目录（可删除桌面内部的文件或子文件夹）"),
            ("Documents", "受保护的文档根目录（可删除内部子项）"),
            ("Downloads", "受保护的下载根目录（可删除内部子项）"),
            ("AppData", "受保护的 AppData 根目录"),
        ] {
            protected_exact.push((
                normalize_for_compare(&format!(r"{profile}\{sub}")),
                label,
            ));
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let dir_norm = normalize_for_compare(&dir.to_string_lossy());
            if norm == dir_norm || is_ancestor_of(&norm, &dir_norm) {
                return Some("不能删除 ForceShredder 程序自身所在目录".to_string());
            }
        }
    }

    let mut seen = HashSet::new();
    for (crit, reason) in protected_exact {
        if !seen.insert(crit.clone()) {
            continue;
        }
        if norm == crit || is_ancestor_of(&norm, &crit) {
            return Some(reason.to_string());
        }
    }

    // Reject relative paths that lack drive/UNC root
    let p = Path::new(raw);
    if !p.is_absolute() && !raw.starts_with(r"\\") {
        return Some("仅支持绝对路径".to_string());
    }

    None
}

pub fn classify_process(name: &str, pid: u32) -> (bool, bool) {
    if pid <= 4 || pid == std::process::id() {
        return (true, false);
    }
    let lower = name.trim().to_ascii_lowercase();
    let critical = matches!(
        lower.as_str(),
        "system"
            | "idle"
            | "system idle process"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "winlogon.exe"
            | "dwm.exe"
            | "svchost.exe"
            | "fontdrvhost.exe"
            | "memory compression"
            | "registry"
            | "audiodg.exe"
    );
    if critical {
        return (true, false);
    }
    let caution = lower == "explorer.exe";
    (false, caution)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_paths_block_roots_but_allow_desktop_child() {
        assert!(check_protected_path(r"C:\").is_some());
        assert!(check_protected_path(r"D:\").is_some());
        assert!(check_protected_path(r"C:\Windows").is_some());
        assert!(check_protected_path(r"C:\Windows\System32").is_some());
        assert!(check_protected_path(r"C:\Windows\Temp\junk.tmp").is_none());
        assert!(check_protected_path(r"C:\Users").is_some());
        assert!(check_protected_path(r"\\server\share").is_some());

        if let Ok(profile) = std::env::var("USERPROFILE") {
            let desktop = format!(r"{profile}\Desktop");
            let desktop_child = format!(r"{profile}\Desktop\outputs");
            assert!(check_protected_path(&desktop).is_some());
            assert!(check_protected_path(&desktop_child).is_none());
        }
    }

    #[test]
    fn critical_processes_are_guarded() {
        assert_eq!(classify_process("csrss.exe", 500), (true, false));
        assert_eq!(classify_process("System", 4), (true, false));
        assert_eq!(classify_process("explorer.exe", 4200), (false, true));
        assert_eq!(classify_process("node.exe", 9999), (false, false));
    }
}
