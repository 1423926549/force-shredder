import {
  FileText,
  Folder,
  Link2,
  Lock,
  RefreshCw,
  ShieldAlert,
  X,
} from "lucide-react";
import { formatBytes, type TargetInfo } from "../types";

interface TargetListProps {
  targets: TargetInfo[];
  scanningPath: string | null;
  isBusy: boolean;
  onRemove: (path: string) => void;
  onScanLocks: (path: string) => void;
  onOpenLocks: (target: TargetInfo) => void;
}

export function TargetList({
  targets,
  scanningPath,
  isBusy,
  onRemove,
  onScanLocks,
  onOpenLocks,
}: TargetListProps) {
  return (
    <div className="flex-1 overflow-y-auto pr-1 space-y-2">
      {targets.map((target) => {
        const lockCount = target.lockingProcesses.length;
        const isScanning = scanningPath === target.path;

        return (
          <div
            key={target.path}
            className={`group rounded-xl p-3.5 border transition-colors ${
              target.isProtected
                ? "bg-rose-950/20 border-rose-500/30"
                : "bg-[#131722]/90 border-white/[0.07] hover:border-white/15"
            }`}
          >
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-start gap-3 min-w-0 flex-1">
                <div
                  className={`w-10 h-10 rounded-xl flex items-center justify-center shrink-0 border ${
                    target.isProtected
                      ? "bg-rose-500/15 border-rose-500/30 text-rose-400"
                      : target.kind === "symlink"
                        ? "bg-cyan-500/10 border-cyan-500/25 text-cyan-400"
                        : target.kind === "directory"
                          ? "bg-amber-500/10 border-amber-500/25 text-amber-400"
                          : "bg-sky-500/10 border-sky-500/25 text-sky-400"
                  }`}
                >
                  {target.isProtected ? (
                    <ShieldAlert className="w-5 h-5" />
                  ) : target.kind === "symlink" ? (
                    <Link2 className="w-5 h-5" />
                  ) : target.kind === "directory" ? (
                    <Folder className="w-5 h-5" />
                  ) : (
                    <FileText className="w-5 h-5" />
                  )}
                </div>

                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-sm font-semibold text-slate-100 truncate max-w-[320px]">
                      {target.displayName}
                    </span>

                    {target.kind === "missing" && (
                      <span className="px-2 py-0.5 rounded-md text-[11px] font-medium bg-slate-500/15 text-slate-300 border border-slate-500/25">
                        路径不存在
                      </span>
                    )}

                    {target.isReparsePoint && !target.isProtected && (
                      <span className="px-2 py-0.5 rounded-md text-[11px] font-medium bg-cyan-500/15 text-cyan-300 border border-cyan-500/25">
                        符号链接 · 仅删链接本身
                      </span>
                    )}

                    {target.isProtected && (
                      <span className="px-2 py-0.5 rounded-md text-[11px] font-medium bg-rose-500/20 text-rose-300 border border-rose-500/35">
                        系统保护 · 已排除删除
                      </span>
                    )}

                    {!target.isProtected && lockCount > 0 && (
                      <button
                        type="button"
                        onClick={() => onOpenLocks(target)}
                        className="flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-amber-500/15 hover:bg-amber-500/25 text-amber-300 border border-amber-500/35 transition-colors cursor-pointer"
                      >
                        <Lock className="w-3 h-3" />
                        <span>被 {lockCount} 个进程占用 · 查看/解锁</span>
                      </button>
                    )}
                  </div>

                  <p
                    className="text-xs text-slate-400 truncate mt-0.5 font-mono"
                    title={target.path}
                  >
                    {target.path}
                  </p>

                  {target.isProtected && target.protectionReason ? (
                    <p className="text-xs text-rose-300/90 mt-1.5">
                      保护原因：{target.protectionReason}
                    </p>
                  ) : (
                    <div className="flex items-center gap-3 mt-1.5 text-[11px] text-slate-400 tabular-nums">
                      <span>
                        类型：
                        {target.kind === "directory"
                          ? "文件夹"
                          : target.kind === "symlink"
                            ? "联接/符号链接"
                            : target.kind === "file"
                              ? "文件"
                              : "未知"}
                      </span>
                      {target.kind !== "missing" && !target.isReparsePoint && (
                        <>
                          <span>•</span>
                          <span>
                            约 {target.itemCount.toLocaleString()}
                            {target.countTruncated ? "+" : ""} 项
                          </span>
                          <span>•</span>
                          <span>{formatBytes(target.sizeBytes)}</span>
                        </>
                      )}
                    </div>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-1 shrink-0">
                {!target.isProtected && !target.isReparsePoint && target.kind !== "missing" && (
                  <button
                    type="button"
                    disabled={isBusy || isScanning}
                    onClick={() => onScanLocks(target.path)}
                    title="检测占用进程"
                    className="p-2 rounded-lg text-slate-400 hover:text-amber-300 hover:bg-white/[0.06] transition-colors cursor-pointer disabled:opacity-40"
                  >
                    <RefreshCw
                      className={`w-4 h-4 ${isScanning ? "animate-spin text-amber-300" : ""}`}
                    />
                  </button>
                )}
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => onRemove(target.path)}
                  title="从列表移除"
                  className="p-2 rounded-lg text-slate-400 hover:text-rose-300 hover:bg-rose-500/10 transition-colors cursor-pointer disabled:opacity-40"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
}
