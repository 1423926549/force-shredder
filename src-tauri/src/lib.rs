pub mod acl;
pub mod elevator;
pub mod locks;
pub mod models;
pub mod paths;
pub mod safety;
pub mod shredder;

use std::path::PathBuf;

use models::{AppStatus, DeleteOptions, LockingProcess, TargetDeleteResult, TargetInfo};

pub fn run_elevated_worker_cli(job_path: &str, result_path: &str) {
    #[cfg(windows)]
    elevator::execute_worker_cli(job_path, result_path);
}

#[tauri::command]
fn get_app_status() -> AppStatus {
    AppStatus {
        #[cfg(windows)]
        is_elevated: acl::is_process_elevated(),
        #[cfg(not(windows))]
        is_elevated: false,
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[tauri::command]
async fn inspect_paths(paths: Vec<String>) -> Result<Vec<TargetInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| shredder::inspect_target(&p))
            .collect()
    })
    .await
    .map_err(|e| format!("检测任务失败: {e}"))
}

#[tauri::command]
async fn scan_locks(path: String) -> Result<Vec<LockingProcess>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            locks::find_locking_processes(&PathBuf::from(path))
        }
        #[cfg(not(windows))]
        {
            Ok(Vec::new())
        }
    })
    .await
    .map_err(|e| format!("占用扫描失败: {e}"))?
}

#[tauri::command]
async fn kill_process(pid: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            locks::terminate_process(pid)
        }
        #[cfg(not(windows))]
        {
            Err("仅支持 Windows".to_string())
        }
    })
    .await
    .map_err(|e| format!("结束进程任务失败: {e}"))?
}

#[tauri::command]
async fn force_delete_targets(
    paths: Vec<String>,
    options: DeleteOptions,
) -> Result<Vec<TargetDeleteResult>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        {
            shredder::force_delete_batch(paths, options)
        }
        #[cfg(not(windows))]
        {
            let _ = (paths, options);
            Vec::new()
        }
    })
    .await
    .map_err(|e| format!("执行强制删除失败: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_app_status,
            inspect_paths,
            scan_locks,
            kill_process,
            force_delete_targets,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ForceShredder");
}
