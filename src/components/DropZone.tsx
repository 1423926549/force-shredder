import { FilePlus2, FolderPlus, Trash2, UploadCloud } from "lucide-react";

interface DropZoneProps {
  hasTargets: boolean;
  isDragging: boolean;
  isBusy: boolean;
  onPickFolders: () => void;
  onPickFiles: () => void;
  onClearAll: () => void;
}

export function DropZone({
  hasTargets,
  isDragging,
  isBusy,
  onPickFolders,
  onPickFiles,
  onClearAll,
}: DropZoneProps) {
  if (!hasTargets) {
    return (
      <div
        className={`flex-1 flex flex-col items-center justify-center rounded-2xl border-2 border-dashed transition-all duration-200 p-8 relative overflow-hidden ${
          isDragging
            ? "border-rose-400 bg-rose-500/10 shadow-[0_0_50px_-12px_rgba(244,63,94,0.45)] scale-[0.995]"
            : "border-white/10 bg-[#131722]/75 hover:border-white/20"
        }`}
      >
        <div className="pointer-events-none absolute -top-24 left-1/2 -translate-x-1/2 w-80 h-48 rounded-full bg-rose-500/10 blur-3xl" />

        <div
          className={`w-16 h-16 rounded-2xl flex items-center justify-center mb-5 transition-transform duration-200 ${
            isDragging
              ? "bg-rose-500/20 text-rose-300 scale-110 ring-1 ring-rose-400/40"
              : "bg-white/[0.04] text-rose-400 ring-1 ring-white/10"
          }`}
        >
          <UploadCloud className="w-8 h-8" />
        </div>

        <h1 className="text-lg font-semibold text-slate-100 mb-1.5">
          {isDragging ? "松开鼠标即可添加到粉碎队列" : "将顽固文件或文件夹拖放到此处"}
        </h1>
        <p className="text-xs text-slate-400 text-center max-w-md leading-relaxed mb-6">
          自动修复 NTFS 所有权与拒绝访问权限、清理只读/系统属性、识别占用进程并支持超长路径与重启后删除兜底。
        </p>

        <div className="flex items-center gap-3 z-10">
          <button
            type="button"
            disabled={isBusy}
            onClick={onPickFolders}
            className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-rose-600 hover:bg-rose-500 active:scale-[0.98] text-white text-sm font-medium shadow-lg shadow-rose-900/30 transition-all cursor-pointer disabled:opacity-50"
          >
            <FolderPlus className="w-4 h-4" />
            <span>选择文件夹</span>
          </button>
          <button
            type="button"
            disabled={isBusy}
            onClick={onPickFiles}
            className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-white/[0.06] hover:bg-white/[0.11] active:scale-[0.98] text-slate-200 text-sm font-medium border border-white/10 transition-all cursor-pointer disabled:opacity-50"
          >
            <FilePlus2 className="w-4 h-4" />
            <span>选择文件</span>
          </button>
        </div>
      </div>
    );
  }

  return (
    <div
      className={`rounded-xl px-4 py-2.5 border transition-all flex items-center justify-between gap-3 shrink-0 ${
        isDragging
          ? "border-rose-400 bg-rose-500/15"
          : "border-white/[0.08] bg-[#131722]/85"
      }`}
    >
      <div className="flex items-center gap-2.5 text-xs text-slate-300">
        <UploadCloud className="w-4 h-4 text-rose-400 shrink-0" />
        <span>继续拖放更多项目，或点击右侧按钮添加</span>
      </div>
      <div className="flex items-center gap-2">
        <button
          type="button"
          disabled={isBusy}
          onClick={onPickFolders}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] text-xs font-medium text-slate-200 border border-white/10 transition-colors cursor-pointer disabled:opacity-50"
        >
          <FolderPlus className="w-3.5 h-3.5 text-rose-400" />
          <span>添加文件夹</span>
        </button>
        <button
          type="button"
          disabled={isBusy}
          onClick={onPickFiles}
          className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] text-xs font-medium text-slate-200 border border-white/10 transition-colors cursor-pointer disabled:opacity-50"
        >
          <FilePlus2 className="w-3.5 h-3.5 text-sky-400" />
          <span>添加文件</span>
        </button>
        <button
          type="button"
          disabled={isBusy}
          onClick={onClearAll}
          className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-xs text-slate-400 hover:text-rose-300 hover:bg-rose-500/10 transition-colors cursor-pointer disabled:opacity-50"
        >
          <Trash2 className="w-3.5 h-3.5" />
          <span>清空</span>
        </button>
      </div>
    </div>
  );
}
