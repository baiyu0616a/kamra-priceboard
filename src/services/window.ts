import { invoke } from "@tauri-apps/api/core";
import type { AppSettings, MonitorInfo, WindowState } from "../types/window";

/** 列出全部显示器（Windows 枚举顺序；`isCurrent` 表示窗口当前所在显示器）。 */
export function getMonitors(): Promise<MonitorInfo[]> {
  return invoke<MonitorInfo[]>("get_monitors");
}

/** 读取当前窗口运行期状态。 */
export function getWindowState(): Promise<WindowState> {
  return invoke<WindowState>("get_window_state");
}

/** 进入/退出全屏（保持无边框；与置顶互相独立）。 */
export function setFullscreen(on: boolean): Promise<WindowState> {
  return invoke<WindowState>("set_fullscreen", { on });
}

/** 恢复/取消窗口置顶（与全屏互相独立）。 */
export function setAlwaysOnTop(on: boolean): Promise<WindowState> {
  return invoke<WindowState>("set_always_on_top", { on });
}

/** 把窗口移到指定索引的显示器（全屏状态下保持全屏）。 */
export function moveToMonitor(index: number): Promise<WindowState> {
  return invoke<WindowState>("move_to_monitor", { index });
}

/** 读取非敏感配置。 */
export function getSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_settings");
}

/** 保存非敏感配置；Rust 侧持久化到 Tauri Store 并立即应用窗口偏好。 */
export function saveSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke<AppSettings>("save_settings", { settings });
}

/** 正常退出应用。 */
export function quitApp(): Promise<void> {
  return invoke<void>("quit_app");
}
