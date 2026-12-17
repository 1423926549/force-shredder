# ForceShredder · 极速强删

基于 **Tauri v2（Rust + React + TypeScript + Tailwind CSS v4）** 构建的 Windows 桌面端顽固文件与文件夹强制删除工具。

## 核心功能

- **拖拽即用 + 按需 UAC 提权**：主界面以普通权限运行，绕开 Windows UIPI 拖拽限制；遇到需管理员权限才能处理的目录时，自动通过单次 UAC 提权在后台完成强删。
- **NTFS 所有权与权限修复**：调用 Win32 安全 API 夺取所有权并重建受保护 DACL（清除 `DENY` 拒绝规则），同时移除只读、系统与隐藏属性。
- **占用进程检测与一键解锁**：集成 Windows Restart Manager API 扫描占用文件的进程，支持一键结束非核心占用进程（保护系统关键进程，并对 `explorer.exe` 提供二次确认）。
- **超长路径、符号链接安全与重启兜底**：全程使用 `\\?\` 扩展路径；删除符号链接/目录联接时仅移除链接本身而不递归源目录；对系统内核锁定的文件支持登记 `MoveFileExW` 重启后删除。
- **系统关键目录保护与二次确认**：默认拦截盘符根目录、`C:\Windows`、`Program Files`、`Users`、用户主目录及桌面根目录本身（允许正常清理桌面内的文件与子目录），并在粉碎前提示永久删除风险。

## 本地开发与构建

```powershell
npm.cmd install
npm.cmd run tauri dev
npm.cmd run tauri build
```
