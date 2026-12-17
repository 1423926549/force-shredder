use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    DeleteFileW, MoveFileExW, RemoveDirectoryW, MOVEFILE_DELAY_UNTIL_REBOOT,
};

use crate::acl;
use crate::elevator;
use crate::locks;
use crate::models::{DeleteOptions, DeleteStatus, TargetDeleteResult, TargetInfo};
use crate::paths::{
    clear_readonly_system_hidden, get_attributes, is_directory_attr, is_reparse_point,
    strip_extended_prefix, to_extended_path, to_wide_null,
};
use crate::safety;

const INSPECT_MAX_ITEMS: u64 = 50_000;
const INSPECT_MAX_DURATION: Duration = Duration::from_millis(1200);

pub fn inspect_target(raw_path: &str) -> TargetInfo {
    let display_path = strip_extended_prefix(raw_path);
    let path = PathBuf::from(&display_path);
    let display_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| display_path.clone());

    let protection_reason = safety::check_protected_path(&display_path);
    let is_protected = protection_reason.is_some();

    let Some(attrs) = get_attributes(&path) else {
        return TargetInfo {
            path: display_path,
            display_name,
            kind: "missing".to_string(),
            size_bytes: 0,
            item_count: 0,
            count_truncated: false,
            is_protected,
            protection_reason,
            is_reparse_point: false,
            locking_processes: Vec::new(),
        };
    };

    let reparse = is_reparse_point(&path);
    let is_dir = is_directory_attr(attrs);

    let kind = if reparse {
        "symlink".to_string()
    } else if is_dir {
        "directory".to_string()
    } else {
        "file".to_string()
    };

    let mut size_bytes = 0u64;
    let mut item_count = 0u64;
    let mut count_truncated = false;

    if reparse {
        item_count = 1;
    } else if !is_dir {
        item_count = 1;
        size_bytes = std::fs::metadata(to_extended_path(&path))
            .map(|m| m.len())
            .unwrap_or(0);
    } else {
        let start = Instant::now();
        let mut queue = VecDeque::new();
        queue.push_back(to_extended_path(&path));
        'walk: while let Some(dir) = queue.pop_front() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                if item_count >= INSPECT_MAX_ITEMS || start.elapsed() > INSPECT_MAX_DURATION {
                    count_truncated = true;
                    break 'walk;
                }
                item_count += 1;
                let ep = entry.path();
                if is_reparse_point(&ep) {
                    continue;
                }
                if let Some(a) = get_attributes(&ep) {
                    if is_directory_attr(a) {
                        queue.push_back(ep);
                    } else if let Ok(meta) = entry.metadata() {
                        size_bytes = size_bytes.saturating_add(meta.len());
                    }
                }
            }
        }
        if item_count == 0 {
            item_count = 1;
        }
    }

    let locking_processes = if is_protected || reparse {
        Vec::new()
    } else {
        locks::find_locking_processes(&path).unwrap_or_default()
    };

    TargetInfo {
        path: display_path,
        display_name,
        kind,
        size_bytes,
        item_count,
        count_truncated,
        is_protected,
        protection_reason,
        is_reparse_point: reparse,
        locking_processes,
    }
}

#[cfg(windows)]
fn win_delete_file(path: &Path) -> Result<(), std::io::Error> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    unsafe { DeleteFileW(PCWSTR(wide.as_ptr())) }.map_err(|_| std::io::Error::last_os_error())
}

#[cfg(windows)]
fn win_remove_dir(path: &Path) -> Result<(), std::io::Error> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    unsafe { RemoveDirectoryW(PCWSTR(wide.as_ptr())) }.map_err(|_| std::io::Error::last_os_error())
}

#[cfg(windows)]
fn is_access_denied(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::PermissionDenied
        || err.raw_os_error() == Some(ERROR_ACCESS_DENIED.0 as i32)
}

#[cfg(windows)]
fn schedule_delete_on_reboot(path: &Path) -> Result<(), String> {
    let ext = to_extended_path(path);
    let wide = to_wide_null(ext.as_os_str());
    unsafe { MoveFileExW(PCWSTR(wide.as_ptr()), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) }
        .map_err(|e| format!("登记重启删除失败: {e}"))
}

#[derive(Default)]
struct DeleteWalkState {
    deleted_items: u64,
    repaired_acl_count: u64,
    remaining_paths: Vec<PathBuf>,
    last_error: Option<String>,
    saw_access_denied: bool,
}

#[cfg(windows)]
fn try_delete_file_item(path: &Path, options: &DeleteOptions, state: &mut DeleteWalkState) {
    if options.clear_attributes {
        let _ = clear_readonly_system_hidden(path);
    }
    match win_delete_file(path) {
        Ok(()) => {
            state.deleted_items += 1;
        }
        Err(e) => {
            if is_access_denied(&e) && options.repair_permissions {
                if acl::repair_item_permissions(path).is_ok() {
                    state.repaired_acl_count += 1;
                }
                if options.clear_attributes {
                    let _ = clear_readonly_system_hidden(path);
                }
                match win_delete_file(path) {
                    Ok(()) => {
                        state.deleted_items += 1;
                        return;
                    }
                    Err(e2) => {
                        if is_access_denied(&e2) {
                            state.saw_access_denied = true;
                        }
                        state.last_error = Some(format!("{}: {}", path.display(), e2));
                        state.remaining_paths.push(path.to_path_buf());
                        return;
                    }
                }
            }
            if is_access_denied(&e) {
                state.saw_access_denied = true;
            }
            state.last_error = Some(format!("{}: {}", path.display(), e));
            state.remaining_paths.push(path.to_path_buf());
        }
    }
}

#[cfg(windows)]
fn try_remove_reparse_item(
    path: &Path,
    is_dir: bool,
    options: &DeleteOptions,
    state: &mut DeleteWalkState,
) {
    if options.clear_attributes {
        let _ = clear_readonly_system_hidden(path);
    }
    let attempt = if is_dir {
        win_remove_dir(path)
    } else {
        win_delete_file(path)
    };
    match attempt {
        Ok(()) => state.deleted_items += 1,
        Err(e) => {
            if is_access_denied(&e) && options.repair_permissions {
                if acl::repair_item_permissions(path).is_ok() {
                    state.repaired_acl_count += 1;
                }
                if options.clear_attributes {
                    let _ = clear_readonly_system_hidden(path);
                }
                let retry = if is_dir {
                    win_remove_dir(path)
                } else {
                    win_delete_file(path)
                };
                match retry {
                    Ok(()) => {
                        state.deleted_items += 1;
                        return;
                    }
                    Err(e2) => {
                        if is_access_denied(&e2) {
                            state.saw_access_denied = true;
                        }
                        state.last_error = Some(format!("{}: {}", path.display(), e2));
                        state.remaining_paths.push(path.to_path_buf());
                        return;
                    }
                }
            }
            if is_access_denied(&e) {
                state.saw_access_denied = true;
            }
            state.last_error = Some(format!("{}: {}", path.display(), e));
            state.remaining_paths.push(path.to_path_buf());
        }
    }
}

#[cfg(windows)]
fn delete_recursive(path: &Path, options: &DeleteOptions, state: &mut DeleteWalkState) {
    let Some(attrs) = get_attributes(path) else {
        return;
    };
    let is_dir = is_directory_attr(attrs);
    if is_reparse_point(path) {
        try_remove_reparse_item(path, is_dir, options, state);
        return;
    }
    if !is_dir {
        try_delete_file_item(path, options, state);
        return;
    }

    if options.clear_attributes {
        let _ = clear_readonly_system_hidden(path);
    }

    let ext = to_extended_path(path);
    let entries_res = match std::fs::read_dir(&ext) {
        Ok(iter) => Ok(iter),
        Err(e) if is_access_denied(&e) && options.repair_permissions => {
            if acl::repair_item_permissions(path).is_ok() {
                state.repaired_acl_count += 1;
            }
            if options.clear_attributes {
                let _ = clear_readonly_system_hidden(path);
            }
            std::fs::read_dir(&ext)
        }
        Err(e) => Err(e),
    };

    match entries_res {
        Ok(entries) => {
            for entry in entries.flatten() {
                let child_display = strip_extended_prefix(&entry.path().to_string_lossy());
                delete_recursive(Path::new(&child_display), options, state);
            }
        }
        Err(e) => {
            if is_access_denied(&e) {
                state.saw_access_denied = true;
            }
            state.last_error = Some(format!("无法列举目录 {}: {}", path.display(), e));
        }
    }

    if options.clear_attributes {
        let _ = clear_readonly_system_hidden(path);
    }
    match win_remove_dir(path) {
        Ok(()) => {
            state.deleted_items += 1;
        }
        Err(e) => {
            if is_access_denied(&e) && options.repair_permissions {
                if acl::repair_item_permissions(path).is_ok() {
                    state.repaired_acl_count += 1;
                }
                if options.clear_attributes {
                    let _ = clear_readonly_system_hidden(path);
                }
                match win_remove_dir(path) {
                    Ok(()) => {
                        state.deleted_items += 1;
                        return;
                    }
                    Err(e2) => {
                        if is_access_denied(&e2) {
                            state.saw_access_denied = true;
                        }
                        state.last_error = Some(format!("{}: {}", path.display(), e2));
                        state.remaining_paths.push(path.to_path_buf());
                        return;
                    }
                }
            }
            if is_access_denied(&e) {
                state.saw_access_denied = true;
            }
            state.last_error = Some(format!("{}: {}", path.display(), e));
            state.remaining_paths.push(path.to_path_buf());
        }
    }
}

#[cfg(windows)]
pub fn delete_single_target(
    raw_path: &str,
    options: &DeleteOptions,
    elevated_mode: bool,
) -> TargetDeleteResult {
    let display_path = strip_extended_prefix(raw_path);
    let mut logs = Vec::new();

    if let Some(reason) = safety::check_protected_path(&display_path) {
        logs.push(format!("安全拦截: {reason}"));
        return TargetDeleteResult {
            path: display_path,
            status: DeleteStatus::Blocked,
            used_elevation: elevated_mode,
            deleted_items: 0,
            logs,
            error: Some(reason),
        };
    }

    let target = Path::new(&display_path);
    if get_attributes(target).is_none() {
        logs.push("目标已不存在，无需清理".to_string());
        return TargetDeleteResult {
            path: display_path,
            status: DeleteStatus::Deleted,
            used_elevation: elevated_mode,
            deleted_items: 0,
            logs,
            error: None,
        };
    }

    if options.kill_locking_processes && !is_reparse_point(target) {
        if let Ok(procs) = locks::find_locking_processes(target) {
            for proc_info in procs {
                if proc_info.is_critical || proc_info.caution {
                    logs.push(format!(
                        "保留受保护/桌面进程: {} (PID {})",
                        proc_info.name, proc_info.pid
                    ));
                    continue;
                }
                match locks::terminate_process(proc_info.pid) {
                    Ok(()) => logs.push(format!(
                        "已结束占用进程: {} (PID {})",
                        proc_info.name, proc_info.pid
                    )),
                    Err(e) => logs.push(format!(
                        "未能结束进程 {} (PID {}): {}",
                        proc_info.name, proc_info.pid, e
                    )),
                }
            }
        }
    }

    let mut state = DeleteWalkState::default();
    delete_recursive(target, options, &mut state);

    if state.repaired_acl_count > 0 {
        logs.push(format!("已修复 {} 项 NTFS 所有权/权限", state.repaired_acl_count));
    }

    if get_attributes(target).is_none() {
        logs.push(format!("彻底删除完成，共移除 {} 个项目", state.deleted_items));
        return TargetDeleteResult {
            path: display_path,
            status: DeleteStatus::Deleted,
            used_elevation: elevated_mode,
            deleted_items: state.deleted_items,
            logs,
            error: None,
        };
    }

    if elevated_mode && options.schedule_reboot_fallback && !state.remaining_paths.is_empty() {
        let mut all_ok = true;
        for rem in &state.remaining_paths {
            if let Err(err) = schedule_delete_on_reboot(rem) {
                all_ok = false;
                logs.push(format!("重启删除登记失败 {}: {}", rem.display(), err));
            }
        }
        if all_ok {
            logs.push(format!(
                "已为 {} 个被内核/系统锁定的项目登记“重启后删除”",
                state.remaining_paths.len()
            ));
            return TargetDeleteResult {
                path: display_path,
                status: DeleteStatus::ScheduledReboot,
                used_elevation: true,
                deleted_items: state.deleted_items,
                logs,
                error: None,
            };
        }
    }

    let err_msg = state
        .last_error
        .unwrap_or_else(|| "部分文件仍无法删除".to_string());
    logs.push(format!("删除未完成: {err_msg}"));

    TargetDeleteResult {
        path: display_path,
        status: DeleteStatus::Failed,
        used_elevation: elevated_mode,
        deleted_items: state.deleted_items,
        logs,
        error: Some(err_msg),
    }
}

#[cfg(windows)]
pub fn force_delete_batch(paths: Vec<String>, options: DeleteOptions) -> Vec<TargetDeleteResult> {
    let currently_elevated = acl::is_process_elevated();
    let mut results = Vec::with_capacity(paths.len());
    let mut need_elevation_indices = Vec::new();
    let mut need_elevation_paths = Vec::new();

    for (idx, p) in paths.iter().enumerate() {
        let res = delete_single_target(p, &options, currently_elevated);
        if res.status == DeleteStatus::Failed && !currently_elevated && options.allow_uac_elevation {
            need_elevation_indices.push(idx);
            need_elevation_paths.push(res.path.clone());
        }
        results.push(res);
    }

    if !need_elevation_paths.is_empty() {
        match elevator::run_elevated_worker(need_elevation_paths, options) {
            Ok(elevated_results) => {
                for (slot_idx, elev_res) in need_elevation_indices.into_iter().zip(elevated_results) {
                    let prev_deleted = results[slot_idx].deleted_items;
                    let mut merged_logs = results[slot_idx].logs.clone();
                    merged_logs.push("--- 已切换至管理员 UAC 提权重试 ---".to_string());
                    merged_logs.extend(elev_res.logs);
                    results[slot_idx] = TargetDeleteResult {
                        path: elev_res.path,
                        status: elev_res.status,
                        used_elevation: true,
                        deleted_items: prev_deleted + elev_res.deleted_items,
                        logs: merged_logs,
                        error: elev_res.error,
                    };
                }
            }
            Err(err) if err == "UAC_CANCELLED" => {
                for slot_idx in need_elevation_indices {
                    results[slot_idx].status = DeleteStatus::Cancelled;
                    results[slot_idx]
                        .logs
                        .push("用户取消了 UAC 管理员提权授权".to_string());
                    results[slot_idx].error = Some("已取消 UAC 管理员授权".to_string());
                }
            }
            Err(err) => {
                for slot_idx in need_elevation_indices {
                    results[slot_idx]
                        .logs
                        .push(format!("提权执行异常: {err}"));
                    results[slot_idx].error = Some(err.clone());
                }
            }
        }
    }

    results
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("forceshredder_test_{label}_{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn force_deletes_directory_with_explicit_deny_acl_and_readonly_files() {
        let root = unique_temp_dir("deny_acl");
        let nested = root.join("sub_folder");
        std::fs::create_dir_all(&nested).unwrap();
        let secret_file = nested.join("locked.txt");
        std::fs::write(&secret_file, b"stubborn content").unwrap();

        // Mark file readonly/hidden/system
        let wide = to_wide_null(secret_file.as_os_str());
        unsafe {
            windows::Win32::Storage::FileSystem::SetFileAttributesW(
                PCWSTR(wide.as_ptr()),
                windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_READONLY
                    | windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN,
            )
            .unwrap();
        }

        // Apply DENY_ACCESS to nested folder
        acl::apply_deny_all_for_test(&nested).unwrap();

        // Standard Rust remove_dir_all should fail with PermissionDenied
        assert!(std::fs::remove_dir_all(&root).is_err());

        // Our force delete engine should repair permissions & remove completely
        let opts = DeleteOptions {
            allow_uac_elevation: false,
            schedule_reboot_fallback: false,
            ..Default::default()
        };
        let res = delete_single_target(&root.to_string_lossy(), &opts, false);
        assert_eq!(res.status, DeleteStatus::Deleted, "logs: {:?}", res.logs);
        assert!(!root.exists());
    }

    #[test]
    fn deleting_junction_leaves_target_intact() {
        let base = unique_temp_dir("junction");
        let real_target = base.join("real_data");
        std::fs::create_dir_all(&real_target).unwrap();
        let sentinel = real_target.join("keep_me.txt");
        std::fs::write(&sentinel, b"do not delete").unwrap();

        let junction = base.join("link_to_real");
        let status = Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction.to_string_lossy(),
                &real_target.to_string_lossy(),
            ])
            .status()
            .unwrap();
        assert!(status.success());
        assert!(is_reparse_point(&junction));

        let opts = DeleteOptions {
            allow_uac_elevation: false,
            schedule_reboot_fallback: false,
            ..Default::default()
        };
        let res = delete_single_target(&junction.to_string_lossy(), &opts, false);
        assert_eq!(res.status, DeleteStatus::Deleted, "logs: {:?}", res.logs);
        assert!(!junction.exists());
        assert!(sentinel.exists(), "Target sentinel file must remain intact!");

        let _ = std::fs::remove_dir_all(&base);
    }
}
