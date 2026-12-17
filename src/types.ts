export interface AppStatus {
  isElevated: boolean;
  version: string;
}

export interface LockingProcess {
  pid: number;
  name: string;
  exePath: string | null;
  appType: string;
  isCritical: boolean;
  caution: boolean;
}

export type TargetKind = "file" | "directory" | "symlink" | "missing";

export interface TargetInfo {
  path: string;
  displayName: string;
  kind: TargetKind;
  sizeBytes: number;
  itemCount: number;
  countTruncated: boolean;
  isProtected: boolean;
  protectionReason: string | null;
  isReparsePoint: boolean;
  lockingProcesses: LockingProcess[];
}

export interface DeleteOptions {
  repairPermissions: boolean;
  clearAttributes: boolean;
  killLockingProcesses: boolean;
  scheduleRebootFallback: boolean;
  allowUacElevation: boolean;
}

export type DeleteStatus =
  | "deleted"
  | "scheduled_reboot"
  | "blocked"
  | "cancelled"
  | "failed";

export interface TargetDeleteResult {
  path: string;
  status: DeleteStatus;
  usedElevation: boolean;
  deletedItems: number;
  logs: string[];
  error: string | null;
}

export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const val = bytes / Math.pow(1024, idx);
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}
