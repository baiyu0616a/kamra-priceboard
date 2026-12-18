import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import { isTauriRuntime } from "./pms";

/** 读取开机自启动当前状态；非 Tauri 环境或调用失败时返回 false。 */
export async function getAutostartEnabled(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  try {
    return await isEnabled();
  } catch {
    return false;
  }
}

/** 启用/关闭开机自启动，返回操作后的实际状态。 */
export async function setAutostartEnabled(on: boolean): Promise<boolean> {
  if (!isTauriRuntime()) return on;
  if (on) {
    await enable();
  } else {
    await disable();
  }
  return await isEnabled();
}
