import { AlertTriangle, Flame, ShieldAlert, X } from "lucide-react";
import { formatBytes, type DeleteOptions, type TargetInfo } from "../types";

interface ConfirmModalProps {
  open: boolean;
  targets: TargetInfo[];
  options: DeleteOptions;
  onCancel: () => void;
  onConfirm: () => void;
}

export function ConfirmModal({
  open,
  targets,
  options,
  onCancel,
  onConfirm,
}: ConfirmModalProps) {
  if (!open) return null;

  const eligible = targets.filter((t) => !t.isProtected);
  const protectedCount = targets.length - eligible.length;
  const totalSize = eligible.reduce((sum, t) => sum + t.sizeBytes, 0);
  const hasSymlinks = eligible.some((t) => t.isReparsePoint);
  const lockedCount = eligible.filter((t) => t.lockingProcesses.length > 0).length;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
      <div className="w-full max-w-lg rounded-2xl bg-[#131722] border border-rose-500/25 shadow-2xl overflow-hidden">
        <div className="px-5 py-4 border-b border-white/[0.08] flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-rose-500/15 border border-rose-500/30 flex items-center justify-center text-rose-400">
              <AlertTriangle className="w-4 h-4" />
            </div>
            <h2 className="text-base font-semibold text-slate-100">
              确认永久强制删除
            </h2>
          </div>
          <button
            type="button"
            onClick={onCancel}
            className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/10 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 space-y-4">
          <div className="rounded-xl p-3.5 bg-rose-500/10 border border-rose-500/25 text-xs text-rose-200 leading-relaxed">
            强制删除会<strong>直接绕过 Windows 回收站永久销毁数据</strong>，无法恢复。请确认目标列表无误。
          </div>

          <div className="grid grid-cols-2 gap-2.5 text-xs">
            <div className="rounded-xl p-3 bg-[#0e1119] border border-white/[0.07]">
              <div className="text-slate-400">待粉碎目标</div>
              <div className="text-base font-semibold text-slate-100 mt-0.5 tabular-nums">
                {eligible.length} 项
              </div>
            </div>
            <div className="rounded-xl p-3 bg-[#0e1119] border border-white/[0.07]">
              <div className="text-slate-400">估算体积</div>
              <div className="text-base font-semibold text-slate-100 mt-0.5 tabular-nums">
                {formatBytes(totalSize)}
              </div>
            </div>
          </div>

          <div className="space-y-1.5 text-xs text-slate-300">
            {protectedCount > 0 && (
              <div className="flex items-center gap-2 text-amber-300">
                <ShieldAlert className="w-4 h-4 shrink-0" />
                <span>已自动跳过 {protectedCount} 个受保护的系统/用户根目录。</span>
              </div>
            )}
            {hasSymlinks && (
              <div className="text-cyan-300">
                • 检测到符号链接/目录联接：仅移除链接本身，不会删除源目录内容。
              </div>
            )}
            {lockedCount > 0 && (
              <div className="text-amber-300">
                • 检测到 {lockedCount} 项存在进程占用：
                {options.killLockingProcesses
                  ? " 将自动尝试结束非核心占用进程。"
                  : " 若遇锁定且无法删除，可能需要手动解锁或重启删除。"}
              </div>
            )}
            {options.allowUacElevation && (
              <div className="text-slate-400">
                • 若普通权限遇到“访问被拒绝”，将弹出一次 Windows UAC 管理员授权完成强删。
              </div>
            )}
          </div>
        </div>

        <div className="px-5 py-3.5 bg-[#0e1119] border-t border-white/[0.07] flex items-center justify-end gap-2.5">
          <button
            type="button"
            onClick={onCancel}
            className="px-4 py-2 rounded-xl text-xs font-medium text-slate-300 bg-white/[0.06] hover:bg-white/[0.12] border border-white/10 transition-colors cursor-pointer"
          >
            取消
          </button>
          <button
            type="button"
            disabled={eligible.length === 0}
            onClick={onConfirm}
            className="flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-semibold text-white bg-rose-600 hover:bg-rose-500 shadow-lg shadow-rose-900/30 transition-colors cursor-pointer disabled:opacity-40"
          >
            <Flame className="w-3.5 h-3.5" />
            <span>立即强制粉碎</span>
          </button>
        </div>
      </div>
    </div>
  );
}
