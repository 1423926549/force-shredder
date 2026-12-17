import { Flame, Minus, ShieldCheck, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AppStatus } from "../types";

interface TitleBarProps {
  status: AppStatus | null;
}

export function TitleBar({ status }: TitleBarProps) {
  const win = getCurrentWindow();

  return (
    <header
      data-tauri-drag-region
      className="h-12 px-4 flex items-center justify-between border-b border-white/[0.07] bg-[#0e1119]/90 backdrop-blur-md shrink-0"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5 pointer-events-none">
        <div className="w-7 h-7 rounded-lg bg-gradient-to-br from-rose-500 to-rose-700 flex items-center justify-center shadow-lg shadow-rose-500/25 ring-1 ring-white/15">
          <Flame className="w-4 h-4 text-white" />
        </div>
        <div className="flex items-baseline gap-2">
          <span className="text-sm font-semibold tracking-wide text-slate-100">
            ForceShredder
          </span>
          <span className="text-[11px] font-medium text-slate-400">
            极速强删 {status ? `v${status.version}` : ""}
          </span>
        </div>
      </div>

      <div className="flex items-center gap-2">
        <div
          className={`flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium border ${
            status?.isElevated
              ? "bg-amber-500/10 text-amber-300 border-amber-500/30"
              : "bg-emerald-500/10 text-emerald-300 border-emerald-500/25"
          }`}
        >
          <ShieldCheck className="w-3.5 h-3.5" />
          <span>
            {status?.isElevated ? "管理员模式" : "拖拽就绪 · 按需 UAC 提权"}
          </span>
        </div>

        <button
          type="button"
          onClick={() => win.minimize()}
          title="最小化"
          className="w-8 h-8 rounded-lg flex items-center justify-center text-slate-400 hover:text-slate-100 hover:bg-white/[0.08] transition-colors cursor-pointer"
        >
          <Minus className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={() => win.close()}
          title="关闭"
          className="w-8 h-8 rounded-lg flex items-center justify-center text-slate-400 hover:text-white hover:bg-rose-500/80 transition-colors cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
}
