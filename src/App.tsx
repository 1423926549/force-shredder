import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { Flame, Loader2, Shield, Sparkles } from "lucide-react";
import { TitleBar } from "./components/TitleBar";
import { DropZone } from "./components/DropZone";
import { TargetList } from "./components/TargetList";
import { LockModal } from "./components/LockModal";
import { ConfirmModal } from "./components/ConfirmModal";
import { ResultPanel } from "./components/ResultPanel";
import {
  formatBytes,
  type AppStatus,
  type DeleteOptions,
  type LockingProcess,
  type TargetDeleteResult,
  type TargetInfo,
} from "./types";

const DEFAULT_OPTIONS: DeleteOptions = {
  repairPermissions: true,
  clearAttributes: true,
  killLockingProcesses: true,
  scheduleRebootFallback: true,
  allowUacElevation: true,
};

export function App() {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [targets, setTargets] = useState<TargetInfo[]>([]);
  const [options, setOptions] = useState<DeleteOptions>(DEFAULT_OPTIONS);
  const [isDragging, setIsDragging] = useState(false);
  const [isInspecting, setIsInspecting] = useState(false);
  const [isDeleting, setIsDeleting] = useState(false);
  const [scanningPath, setScanningPath] = useState<string | null>(null);
  const [lockModalPath, setLockModalPath] = useState<string | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [results, setResults] = useState<TargetDeleteResult[] | null>(null);
  const [bannerError, setBannerError] = useState<string | null>(null);

  useEffect(() => {
    invoke<AppStatus>("get_app_status")
      .then(setStatus)
      .catch(() => {});
  }, []);

  const addPaths = useCallback(async (rawPaths: string[]) => {
    const cleaned = rawPaths.map((p) => p.trim()).filter(Boolean);
    if (cleaned.length === 0) return;

    setBannerError(null);
    setResults(null);
    setIsInspecting(true);
    try {
      const inspected = await invoke<TargetInfo[]>("inspect_paths", {
        paths: cleaned,
      });
      setTargets((prev) => {
        const map = new Map<string, TargetInfo>();
        for (const item of prev) {
          map.set(item.path.toLowerCase(), item);
        }
        for (const item of inspected) {
          map.set(item.path.toLowerCase(), item);
        }
        return Array.from(map.values());
      });
    } catch (e) {
      setBannerError(`分析目标路径失败: ${String(e)}`);
    } finally {
      setIsInspecting(false);
    }
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setIsDragging(true);
        } else if (event.payload.type === "leave") {
          setIsDragging(false);
        } else if (event.payload.type === "drop") {
          setIsDragging(false);
          if (event.payload.paths.length > 0) {
            void addPaths(event.payload.paths);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, [addPaths]);

  async function handlePickFolders() {
    const selected = await open({
      directory: true,
      multiple: true,
      title: "选择需要强制删除的文件夹",
    });
    if (!selected) return;
    const list = Array.isArray(selected) ? selected : [selected];
    await addPaths(list);
  }

  async function handlePickFiles() {
    const selected = await open({
      directory: false,
      multiple: true,
      title: "选择需要强制删除的文件",
    });
    if (!selected) return;
    const list = Array.isArray(selected) ? selected : [selected];
    await addPaths(list);
  }

  async function handleScanLocks(path: string) {
    setScanningPath(path);
    try {
      const procs = await invoke<LockingProcess[]>("scan_locks", { path });
      setTargets((prev) =>
        prev.map((t) => (t.path === path ? { ...t, lockingProcesses: procs } : t))
      );
    } catch (e) {
      setBannerError(`占用检测失败: ${String(e)}`);
    } finally {
      setScanningPath(null);
    }
  }

  async function handleKillProcess(pid: number) {
    await invoke("kill_process", { pid });
  }

  async function handleConfirmDelete() {
    setConfirmOpen(false);
    setBannerError(null);
    setIsDeleting(true);
    try {
      const pathsToDelete = targets.map((t) => t.path);
      const res = await invoke<TargetDeleteResult[]>("force_delete_targets", {
        paths: pathsToDelete,
        options,
      });
      setResults(res);
      setTargets((prev) =>
        prev.filter((t) => {
          const matched = res.find((r) => r.path === t.path);
          return matched && matched.status !== "deleted";
        })
      );
    } catch (e) {
      setBannerError(`强删执行异常: ${String(e)}`);
    } finally {
      setIsDeleting(false);
    }
  }

  const eligibleTargets = useMemo(
    () => targets.filter((t) => !t.isProtected),
    [targets]
  );
  const totalBytes = useMemo(
    () => eligibleTargets.reduce((sum, t) => sum + t.sizeBytes, 0),
    [eligibleTargets]
  );
  const activeLockModalTarget = useMemo(
    () => targets.find((t) => t.path === lockModalPath) ?? null,
    [targets, lockModalPath]
  );

  const isBusy = isInspecting || isDeleting;

  return (
    <div className="h-screen w-screen flex flex-col bg-[#0b0d13] text-slate-100 relative overflow-hidden">
      <div className="pointer-events-none absolute -top-32 -right-24 w-96 h-96 rounded-full bg-rose-600/[0.07] blur-3xl" />
      <div className="pointer-events-none absolute -bottom-32 -left-24 w-96 h-96 rounded-full bg-indigo-600/[0.07] blur-3xl" />

      <TitleBar status={status} />

      <main className="flex-1 flex flex-col min-h-0 p-4 gap-3 relative z-10">
        {bannerError && (
          <div className="px-4 py-2.5 rounded-xl bg-rose-500/15 border border-rose-500/30 text-xs text-rose-200 flex items-center justify-between shrink-0">
            <span>{bannerError}</span>
            <button
              type="button"
              onClick={() => setBannerError(null)}
              className="text-rose-300 hover:text-white ml-4 cursor-pointer"
            >
              关闭
            </button>
          </div>
        )}

        {results ? (
          <ResultPanel results={results} onDone={() => setResults(null)} />
        ) : (
          <>
            <DropZone
              hasTargets={targets.length > 0}
              isDragging={isDragging}
              isBusy={isBusy}
              onPickFolders={handlePickFolders}
              onPickFiles={handlePickFiles}
              onClearAll={() => setTargets([])}
            />

            {targets.length > 0 && (
              <TargetList
                targets={targets}
                scanningPath={scanningPath}
                isBusy={isBusy}
                onRemove={(path) =>
                  setTargets((prev) => prev.filter((t) => t.path !== path))
                }
                onScanLocks={handleScanLocks}
                onOpenLocks={(t) => setLockModalPath(t.path)}
              />
            )}
          </>
        )}

        {!results && (
          <footer className="rounded-xl p-3 bg-[#131722]/90 border border-white/[0.08] flex flex-wrap items-center justify-between gap-3 shrink-0">
            <div className="flex flex-wrap items-center gap-2">
              <OptionChip
                checked={options.repairPermissions}
                label="修复权限与所有权"
                onChange={(v) =>
                  setOptions((o) => ({ ...o, repairPermissions: v }))
                }
              />
              <OptionChip
                checked={options.clearAttributes}
                label="清除只读/系统属性"
                onChange={(v) =>
                  setOptions((o) => ({ ...o, clearAttributes: v }))
                }
              />
              <OptionChip
                checked={options.killLockingProcesses}
                label="自动结束占用进程"
                onChange={(v) =>
                  setOptions((o) => ({ ...o, killLockingProcesses: v }))
                }
              />
              <OptionChip
                checked={options.scheduleRebootFallback}
                label="重启后删除兜底"
                onChange={(v) =>
                  setOptions((o) => ({ ...o, scheduleRebootFallback: v }))
                }
              />
            </div>

            <div className="flex items-center gap-3 ml-auto">
              {eligibleTargets.length > 0 && (
                <div className="text-xs text-slate-400 tabular-nums hidden sm:block">
                  已选 <span className="text-slate-200 font-medium">{eligibleTargets.length}</span> 项 ·{" "}
                  <span className="text-slate-200 font-medium">{formatBytes(totalBytes)}</span>
                </div>
              )}

              <button
                type="button"
                disabled={isBusy || eligibleTargets.length === 0}
                onClick={() => setConfirmOpen(true)}
                className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-gradient-to-r from-rose-600 to-rose-500 hover:from-rose-500 hover:to-rose-400 active:scale-[0.98] text-white text-sm font-semibold shadow-lg shadow-rose-900/35 transition-all cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
              >
                {isDeleting ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin" />
                    <span>正在粉碎...</span>
                  </>
                ) : isInspecting ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin" />
                    <span>分析路径中...</span>
                  </>
                ) : (
                  <>
                    <Flame className="w-4 h-4" />
                    <span>强制粉碎 ({eligibleTargets.length})</span>
                  </>
                )}
              </button>
            </div>
          </footer>
        )}
      </main>

      {isDragging && targets.length > 0 && (
        <div className="pointer-events-none fixed inset-0 z-40 bg-rose-950/30 backdrop-blur-[2px] border-2 border-dashed border-rose-400 flex items-center justify-center">
          <div className="px-6 py-4 rounded-2xl bg-[#131722]/95 border border-rose-400/50 shadow-2xl flex items-center gap-3">
            <Sparkles className="w-5 h-5 text-rose-400" />
            <span className="text-sm font-semibold text-slate-100">
              松开即可加入强制删除队列
            </span>
          </div>
        </div>
      )}

      <LockModal
        target={activeLockModalTarget}
        isScanning={scanningPath !== null}
        onClose={() => setLockModalPath(null)}
        onRefresh={handleScanLocks}
        onKillProcess={handleKillProcess}
      />

      <ConfirmModal
        open={confirmOpen}
        targets={targets}
        options={options}
        onCancel={() => setConfirmOpen(false)}
        onConfirm={handleConfirmDelete}
      />
    </div>
  );
}

function OptionChip({
  checked,
  label,
  onChange,
}: {
  checked: boolean;
  label: string;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
        checked
          ? "bg-rose-500/15 text-rose-200 border-rose-500/35"
          : "bg-white/[0.03] text-slate-400 border-white/[0.07] hover:text-slate-200"
      }`}
    >
      <Shield className={`w-3 h-3 ${checked ? "text-rose-400" : "text-slate-500"}`} />
      <span>{label}</span>
    </button>
  );
}

export default App;
