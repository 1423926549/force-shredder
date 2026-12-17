use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
#[cfg(windows)]
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
#[cfg(windows)]
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::acl;
use crate::models::{DeleteOptions, DeleteStatus, ElevatedJob, ElevatedReport, TargetDeleteResult};
use crate::paths::to_wide_null;
use crate::shredder;

#[cfg(windows)]
pub fn run_elevated_worker(
    paths: Vec<String>,
    options: DeleteOptions,
) -> Result<Vec<TargetDeleteResult>, String> {
    let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径: {e}"))?;
    let temp_dir = std::env::temp_dir();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let pid = std::process::id();

    let job_path = temp_dir.join(format!("forceshredder_job_{pid}_{stamp}.json"));
    let res_path = temp_dir.join(format!("forceshredder_res_{pid}_{stamp}.json"));

    let job = ElevatedJob { paths, options };
    let job_json = serde_json::to_string(&job).map_err(|e| format!("序列化任务失败: {e}"))?;
    std::fs::write(&job_path, job_json).map_err(|e| format!("写入提权任务文件失败: {e}"))?;

    let params = format!(
        "--elevated-worker \"{}\" \"{}\"",
        job_path.to_string_lossy(),
        res_path.to_string_lossy()
    );

    let verb_w = to_wide_null(std::ffi::OsStr::new("runas"));
    let file_w = to_wide_null(exe.as_os_str());
    let params_w = to_wide_null(std::ffi::OsStr::new(&params));

    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb_w.as_ptr()),
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: PCWSTR(params_w.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };

    let exec_res = unsafe { ShellExecuteExW(&mut sei) };
    if let Err(err) = exec_res {
        let _ = std::fs::remove_file(&job_path);
        let _ = std::fs::remove_file(&res_path);
        if err.code().0 as u32 == 0x8007_0000 | ERROR_CANCELLED.0
            || std::io::Error::last_os_error().raw_os_error() == Some(ERROR_CANCELLED.0 as i32)
        {
            return Err("UAC_CANCELLED".to_string());
        }
        return Err(format!("请求管理员权限失败: {err}"));
    }

    if !sei.hProcess.is_invalid() {
        unsafe {
            WaitForSingleObject(sei.hProcess, INFINITE);
            let _ = CloseHandle(sei.hProcess);
        }
    }

    let report_str = std::fs::read_to_string(&res_path);
    let _ = std::fs::remove_file(&job_path);
    let _ = std::fs::remove_file(&res_path);

    let raw = report_str.map_err(|e| format!("未能读取提权子进程输出: {e}"))?;
    let report: ElevatedReport =
        serde_json::from_str(&raw).map_err(|e| format!("解析提权子进程结果失败: {e}"))?;
    Ok(report.results)
}

#[cfg(windows)]
pub fn execute_worker_cli(job_path: &str, result_path: &str) {
    acl::enable_privileges();
    let job_raw = match std::fs::read_to_string(Path::new(job_path)) {
        Ok(s) => s,
        Err(e) => {
            let fallback = ElevatedReport {
                results: vec![TargetDeleteResult {
                    path: job_path.to_string(),
                    status: DeleteStatus::Failed,
                    used_elevation: true,
                    deleted_items: 0,
                    logs: vec!["提权工作进程无法读取任务文件".to_string()],
                    error: Some(e.to_string()),
                }],
            };
            let _ = std::fs::write(result_path, serde_json::to_string(&fallback).unwrap_or_default());
            return;
        }
    };

    let job: ElevatedJob = match serde_json::from_str(&job_raw) {
        Ok(j) => j,
        Err(e) => {
            let fallback = ElevatedReport {
                results: vec![TargetDeleteResult {
                    path: job_path.to_string(),
                    status: DeleteStatus::Failed,
                    used_elevation: true,
                    deleted_items: 0,
                    logs: vec!["提权工作进程解析任务 JSON 失败".to_string()],
                    error: Some(e.to_string()),
                }],
            };
            let _ = std::fs::write(result_path, serde_json::to_string(&fallback).unwrap_or_default());
            return;
        }
    };

    let mut results = Vec::with_capacity(job.paths.len());
    for p in job.paths {
        let mut r = shredder::delete_single_target(&p, &job.options, true);
        r.used_elevation = true;
        results.push(r);
    }

    let report = ElevatedReport { results };
    if let Ok(json) = serde_json::to_string(&report) {
        let _ = std::fs::write(result_path, json);
    }
}
