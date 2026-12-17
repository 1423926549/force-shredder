import { useState } from "react";
import { AlertTriangle, RefreshCw, Shield, Skull, X } from "lucide-react";
import type { LockingProcess, TargetInfo } from "../types";

interface LockModalProps {
  target: TargetInfo | null;
  isScanning: boolean;
  onClose: () => void;
  onRefresh: (path: string) => void;
  onKillProcess: (pid: number) => Promise<void>;
}

export function LockModal({
  target,
  isScanning,
  onClose,
  onRefresh,
  onKillProcess,
}: LockModalProps) {
  const [killingPid, setKillingPid] = useState<number | null>(null);
  const [confirmCautionPid, setConfirmCautionPid] = useState<number | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  if (!target) return null;

  async function handleKill(proc: LockingProcess) {
    if (proc.caution && confirmCautionPid !== proc.pid) {
      setConfirmCautionPid(proc.pid);
      return;
    }
    setErrorMsg(null);
    setKillingPid(proc.pid);
    try {
      await onKillProcess(proc.pid);
      setConfirmCautionPid(null);
      onRefresh(target!.path);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setKillingPid(null);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
      <div className="w-full max-w-xl rounded-2xl bg-[#131722] border border-white/10 shadow-2xl overflow-hidden">
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold text-slate-100">
              文件占用进程 · {target.displayName}
            </h2>
            <p className="text-xs text-slate-400 truncate max-w-md mt-0.5 font-mono">
              {target.path}
            </p>
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              disabled={isScanning}
              onClick={() => onRefresh(target.path)}
              className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs text-slate-300 bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 cursor-pointer disabled:opacity-50"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${isScanning ? "animate-spin" : ""}`} />
              <span>重新扫描</span>
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/10 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="p-5 max-h-[380px] overflow-y-auto space-y-2.5">
          {errorMsg && (
            <div className="p-3 rounded-xl bg-rose-500/15 border border-rose-500/30 text-xs text-rose-200">
              {errorMsg}
            </div>
          )}

          {target.lockingProcesses.length === 0 ? (
            <div className="py-10 text-center text-sm text-slate-400">
              当前未检测到活跃进程句柄占用，可直接执行强删。
            </div>
          ) : (
            target.lockingProcesses.map((proc) => (
              <div
                key={proc.pid}
                className="rounded-xl p-3 bg-[#0e1119] border border-white/[0.07] flex items-center justify-between gap-3"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-sm font-medium text-slate-100">
                      {proc.name}
                    </span>
                    <span className="text-[11px] font-mono tabular-nums px-1.5 py-0.5 rounded bg-white/[0.06] text-slate-300">
                      PID {proc.pid}
                    </span>
                    <span className="text-[11px] text-slate-400">{proc.appType}</span>
                    {proc.isCritical && (
                      <span className="inline-flex items-center gap-1 text-[11px] px-1.5 py-0.5 rounded bg-rose-500/15 text-rose-300 border border-rose-500/25">
                        <Shield className="w-3 h-3" />
                        系统核心
                      </span>
                    )}
                    {proc.caution && (
                      <span className="inline-flex items-center gap-1 text-[11px] px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/25">
                        <AlertTriangle className="w-3 h-3" />
                        谨慎结束（桌面/资源管理器）
                      </span>
                    )}
                  </div>
                  {proc.exePath && (
                    <p
                      className="text-[11px] text-slate-500 truncate mt-1 font-mono"
                      title={proc.exePath}
                    >
                      {proc.exePath}
                    </p>
                  )}
                </div>

                {proc.isCritical ? (
                  <span className="text-xs text-slate-500 shrink-0 px-2">禁止结束</span>
                ) : (
                  <button
                    type="button"
                    disabled={killingPid === proc.pid}
                    onClick={() => handleKill(proc)}
                    className={`shrink-0 flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium transition-colors cursor-pointer disabled:opacity-50 ${
                      confirmCautionPid === proc.pid
                        ? "bg-amber-600 hover:bg-amber-500 text-white"
                        : "bg-rose-600/85 hover:bg-rose-500 text-white"
                    }`}
                  >
                    <Skull className="w-3.5 h-3.5" />
                    <span>
                      {killingPid === proc.pid
                        ? "结束中..."
                        : confirmCautionPid === proc.pid
                          ? "确认结束桌面进程"
                          : "结束进程"}
                    </span>
                  </button>
                )}
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
