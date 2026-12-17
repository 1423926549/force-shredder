use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

#[cfg(windows)]
use windows::core::{PCWSTR, PWSTR};
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, ERROR_MORE_DATA};
#[cfg(windows)]
use windows::Win32::System::RestartManager::{
    RmEndSession, RmGetList, RmRegisterResources, RmStartSession, CCH_RM_SESSION_KEY,
    RM_PROCESS_INFO,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};

use crate::models::LockingProcess;
use crate::paths::{get_attributes, is_directory_attr, is_reparse_point, to_extended_path, to_wide_null};
use crate::safety::classify_process;

#[cfg(windows)]
fn collect_sample_files(root: &Path, max_files: usize) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Some(attrs) = get_attributes(root) else {
        return files;
    };
    if !is_directory_attr(attrs) {
        files.push(to_extended_path(root));
        return files;
    }
    if is_reparse_point(root) {
        return files;
    }

    let mut queue = VecDeque::new();
    queue.push_back(to_extended_path(root));

    while let Some(dir) = queue.pop_front() {
        if files.len() >= max_files {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if files.len() >= max_files {
                break;
            }
            let p = entry.path();
            if is_reparse_point(&p) {
                continue;
            }
            if let Some(a) = get_attributes(&p) {
                if is_directory_attr(a) {
                    queue.push_back(p);
                } else {
                    files.push(p);
                }
            }
        }
    }
    files
}

#[cfg(windows)]
fn query_process_exe(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        if ok.is_ok() && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn app_type_label(app_type: i32) -> String {
    match app_type {
        1 => "桌面应用".to_string(),
        2 => "后台程序".to_string(),
        3 => "系统服务".to_string(),
        4 => "资源管理器".to_string(),
        5 => "控制台程序".to_string(),
        _ => "其他进程".to_string(),
    }
}

#[cfg(windows)]
pub fn find_locking_processes(path: &Path) -> Result<Vec<LockingProcess>, String> {
    let files = collect_sample_files(path, 384);
    if files.is_empty() {
        return Ok(Vec::new());
    }

    let mut session: u32 = 0;
    let mut session_key = [0u16; (CCH_RM_SESSION_KEY as usize) + 1];
    let start_err = unsafe { RmStartSession(&mut session, 0, PWSTR(session_key.as_mut_ptr())) };
    if start_err.0 != 0 {
        return Err(format!("启动 Restart Manager 会话失败 (Win32={})", start_err.0));
    }

    let mut found: HashMap<u32, LockingProcess> = HashMap::new();

    for chunk in files.chunks(64) {
        let wide_storage: Vec<Vec<u16>> = chunk
            .iter()
            .map(|p| to_wide_null(p.as_os_str()))
            .collect();
        let ptrs: Vec<PCWSTR> = wide_storage.iter().map(|w| PCWSTR(w.as_ptr())).collect();
        let reg_err = unsafe { RmRegisterResources(session, Some(&ptrs), None, None) };
        if reg_err.0 != 0 {
            continue;
        }
    }

    let mut needed: u32 = 0;
    let mut count: u32 = 0;
    let mut reboot_reasons: u32 = 0;
    let first = unsafe {
        RmGetList(
            session,
            &mut needed,
            &mut count,
            None,
            &mut reboot_reasons,
        )
    };
    if first == ERROR_MORE_DATA && needed > 0 {
        let mut infos = vec![RM_PROCESS_INFO::default(); needed as usize];
        count = needed;
        let second = unsafe {
            RmGetList(
                session,
                &mut needed,
                &mut count,
                Some(infos.as_mut_ptr()),
                &mut reboot_reasons,
            )
        };
        if second.0 == 0 {
            for info in infos.into_iter().take(count as usize) {
                let pid = info.Process.dwProcessId;
                if pid == std::process::id() {
                    continue;
                }
                let raw_name = String::from_utf16_lossy(&info.strAppName);
                let app_name = raw_name.trim_end_matches('\0').trim().to_string();
                let exe_path = query_process_exe(pid);
                let display_name = if !app_name.is_empty() {
                    app_name
                } else if let Some(ref exe) = exe_path {
                    Path::new(exe)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| format!("PID {pid}"))
                } else {
                    format!("PID {pid}")
                };
                let exe_basename = exe_path
                    .as_deref()
                    .and_then(|e| Path::new(e).file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| display_name.clone());
                let (is_critical, caution) = classify_process(&exe_basename, pid);

                found.entry(pid).or_insert(LockingProcess {
                    pid,
                    name: display_name,
                    exe_path,
                    app_type: app_type_label(info.ApplicationType.0),
                    is_critical,
                    caution,
                });
            }
        }
    }

    unsafe {
        let _ = RmEndSession(session);
    }

    let mut list: Vec<LockingProcess> = found.into_values().collect();
    list.sort_by_key(|p| (p.is_critical, p.caution, p.pid));
    Ok(list)
}

#[cfg(windows)]
pub fn terminate_process(pid: u32) -> Result<(), String> {
    let exe_name = query_process_exe(pid)
        .and_then(|p| Path::new(&p).file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default();
    let (is_critical, _) = classify_process(&exe_name, pid);
    if is_critical {
        return Err(format!("出于系统稳定考虑，禁止结束核心系统进程 (PID {pid})"));
    }

    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, false, pid)
            .map_err(|e| format!("无法打开进程句柄 (PID {pid}): {e}"))?;
        let res = TerminateProcess(handle, 1);
        let _ = CloseHandle(handle);
        res.map_err(|e| format!("结束进程失败 (PID {pid}): {e}"))
    }
}
