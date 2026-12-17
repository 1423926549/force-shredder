import { useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  RotateCcw,
  ShieldAlert,
  ShieldCheck,
} from "lucide-react";
import type { DeleteStatus, TargetDeleteResult } from "../types";

interface ResultPanelProps {
  results: TargetDeleteResult[];
  onDone: () => void;
}

const STATUS_META: Record<
  DeleteStatus,
  { label: string; badgeClass: string; Icon: typeof CheckCircle2 }
> = {
  deleted: {
    label: "已彻底删除",
    badgeClass: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
    Icon: CheckCircle2,
  },
  scheduled_reboot: {
    label: "已安排重启后删除",
    badgeClass: "bg-amber-500/15 text-amber-300 border-amber-500/30",
    Icon: Clock,
  },
  blocked: {
    label: "受系统保护跳过",
    badgeClass: "bg-sky-500/15 text-sky-300 border-sky-500/30",
    Icon: ShieldAlert,
  },
  cancelled: {
    label: "已取消管理员授权",
    badgeClass: "bg-slate-500/20 text-slate-300 border-slate-500/30",
    Icon: AlertCircle,
  },
  failed: {
    label: "删除失败",
    badgeClass: "bg-rose-500/15 text-rose-300 border-rose-500/30",
    Icon: AlertCircle,
  },
};

export function ResultPanel({ results, onDone }: ResultPanelProps) {
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});

  const deletedCount = results.filter((r) => r.status === "deleted").length;
  const rebootCount = results.filter((r) => r.status === "scheduled_reboot").length;
  const failedCount = results.filter((r) => r.status === "failed").length;

  return (
    <div className="flex-1 flex flex-col min-h-0 gap-3">
      <div className="rounded-xl p-4 bg-[#131722]/95 border border-white/[0.08] flex items-center justify-between gap-4 shrink-0">
        <div>
          <h2 className="text-sm font-semibold text-slate-100">强制粉碎执行报告</h2>
          <p className="text-xs text-slate-400 mt-0.5 tabular-nums">
            共处理 {results.length} 项：成功删除 {deletedCount} 项
            {rebootCount > 0 ? `，安排重启删除 ${rebootCount} 项` : ""}
            {failedCount > 0 ? `，失败 ${failedCount} 项` : ""}
          </p>
        </div>
        <button
          type="button"
          onClick={onDone}
          className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs font-medium text-slate-200 bg-white/[0.07] hover:bg-white/[0.13] border border-white/10 transition-colors cursor-pointer"
        >
          <RotateCcw className="w-3.5 h-3.5" />
          <span>返回继续清理</span>
        </button>
      </div>

      <div className="flex-1 overflow-y-auto space-y-2 pr-1">
        {results.map((res) => {
          const meta = STATUS_META[res.status];
          const Icon = meta.Icon;
          const isOpen = !!expanded[res.path];

          return (
            <div
              key={res.path}
              className="rounded-xl bg-[#131722]/90 border border-white/[0.07] overflow-hidden"
            >
              <button
                type="button"
                onClick={() =>
                  setExpanded((prev) => ({ ...prev, [res.path]: !prev[res.path] }))
                }
                className="w-full p-3.5 flex items-center justify-between gap-3 text-left hover:bg-white/[0.02] transition-colors cursor-pointer"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span
                      className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium border ${meta.badgeClass}`}
                    >
                      <Icon className="w-3.5 h-3.5" />
                      <span>{meta.label}</span>
                    </span>
                    {res.usedElevation && (
                      <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium bg-amber-500/10 text-amber-300 border border-amber-500/25">
                        <ShieldCheck className="w-3 h-3" />
                        <span>已启用 UAC 提权</span>
                      </span>
                    )}
                    {res.deletedItems > 0 && (
                      <span className="text-[11px] text-slate-400 tabular-nums">
                        移除 {res.deletedItems.toLocaleString()} 个对象
                      </span>
                    )}
                  </div>
                  <p className="text-xs text-slate-300 font-mono truncate mt-1.5" title={res.path}>
                    {res.path}
                  </p>
                  {res.error && (
                    <p className="text-xs text-rose-300 mt-1">{res.error}</p>
                  )}
                </div>

                <div className="text-slate-400 shrink-0">
                  {isOpen ? (
                    <ChevronDown className="w-4 h-4" />
                  ) : (
                    <ChevronRight className="w-4 h-4" />
                  )}
                </div>
              </button>

              {isOpen && res.logs.length > 0 && (
                <div className="px-4 pb-3.5 pt-2 border-t border-white/[0.06] bg-[#0c0f17] space-y-1">
                  {res.logs.map((line, i) => (
                    <div key={i} className="text-[11px] text-slate-400 font-mono">
                      • {line}
                    </div>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
