use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub is_elevated: bool,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LockingProcess {
    pub pid: u32,
    pub name: String,
    pub exe_path: Option<String>,
    pub app_type: String,
    pub is_critical: bool,
    pub caution: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInfo {
    pub path: String,
    pub display_name: String,
    pub kind: String, // "file" | "directory" | "symlink" | "missing"
    pub size_bytes: u64,
    pub item_count: u64,
    pub count_truncated: bool,
    pub is_protected: bool,
    pub protection_reason: Option<String>,
    pub is_reparse_point: bool,
    pub locking_processes: Vec<LockingProcess>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteOptions {
    pub repair_permissions: bool,
    pub clear_attributes: bool,
    pub kill_locking_processes: bool,
    pub schedule_reboot_fallback: bool,
    pub allow_uac_elevation: bool,
}

impl Default for DeleteOptions {
    fn default() -> Self {
        Self {
            repair_permissions: true,
            clear_attributes: true,
            kill_locking_processes: true,
            schedule_reboot_fallback: true,
            allow_uac_elevation: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeleteStatus {
    Deleted,
    ScheduledReboot,
    Blocked,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetDeleteResult {
    pub path: String,
    pub status: DeleteStatus,
    pub used_elevation: bool,
    pub deleted_items: u64,
    pub logs: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevatedJob {
    pub paths: Vec<String>,
    pub options: DeleteOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevatedReport {
    pub results: Vec<TargetDeleteResult>,
}
