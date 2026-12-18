import { reactive, readonly, type DeepReadonly } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import * as windowApi from "../services/window";
import { isTauriRuntime } from "../services/pms";
import type { MonitorInfo, WindowState } from "../types/window";

interface WindowManagerState {
  monitors: MonitorInfo[];
  windowState: WindowState | null;
  /** 首次状态同步是否完成 */
  ready: boolean;
  /** 最近一次操作/同步的错误（空串表示无错误） */
  error: string;
  /** 是否有命令在执行中 */
  busy: boolean;
}

const state = reactive<WindowManagerState>({
  monitors: [],
  windowState: null,
  ready: false,
  error: "",
  busy: false,
});

let started = false;
let unlisten: UnlistenFn | null = null;
let pending = 0;

function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}

async function refreshMonitors(): Promise<void> {
  state.monitors = await windowApi.getMonitors();
}

async function refreshState(): Promise<void> {
  state.windowState = await windowApi.getWindowState();
}

/** 重新拉取窗口状态与显示器列表。 */
async function refresh(): Promise<void> {
  try {
    await Promise.all([refreshState(), refreshMonitors()]);
    state.error = "";
  } catch (err) {
    state.error = errorMessage(err);
  }
}

/** 串行化窗口操作，避免并发调用导致状态错乱。 */
async function run<T>(action: () => Promise<T>): Promise<T | null> {
  pending += 1;
  state.busy = true;
  try {
    const result = await action();
    state.error = "";
    return result;
  } catch (err) {
    state.error = errorMessage(err);
    return null;
  } finally {
    pending -= 1;
    state.busy = pending > 0;
  }
}

async function applyState(next: WindowState | null): Promise<void> {
  if (!next) return;
  state.windowState = next;
  try {
    await refreshMonitors();
  } catch (err) {
    state.error = errorMessage(err);
  }
}

/** 初始化：监听 Rust 侧广播的 window-state-changed，并同步一次当前状态。 */
async function init(): Promise<void> {
  if (started) return;
  started = true;
  if (!isTauriRuntime()) {
    // 浏览器预览（无 Tauri IPC）：跳过窗口管理
    state.ready = true;
    return;
  }
  try {
    unlisten = await listen<WindowState>("window-state-changed", (event) => {
      state.windowState = event.payload;
      refreshMonitors().catch((err: unknown) => {
        state.error = errorMessage(err);
      });
    });
    await Promise.all([refreshState(), refreshMonitors()]);
    state.ready = true;
    state.error = "";
  } catch (err) {
    state.ready = true;
    state.error = errorMessage(err);
  }
}

async function dispose(): Promise<void> {
  if (unlisten) {
    unlisten();
    unlisten = null;
  }
  started = false;
}

async function toggleFullscreen(): Promise<void> {
  const current = state.windowState;
  if (!current) return;
  const next = await run(() => windowApi.setFullscreen(!current.fullscreen));
  await applyState(next);
}

async function toggleAlwaysOnTop(): Promise<void> {
  const current = state.windowState;
  if (!current) return;
  const next = await run(() => windowApi.setAlwaysOnTop(!current.alwaysOnTop));
  await applyState(next);
}

async function moveToMonitor(index: number): Promise<void> {
  const next = await run(() => windowApi.moveToMonitor(index));
  await applyState(next);
}

async function quit(): Promise<void> {
  await run(() => windowApi.quitApp());
}

export function useWindowManager(): {
  state: DeepReadonly<WindowManagerState>;
  init: typeof init;
  dispose: typeof dispose;
  refresh: typeof refresh;
  toggleFullscreen: typeof toggleFullscreen;
  toggleAlwaysOnTop: typeof toggleAlwaysOnTop;
  moveToMonitor: typeof moveToMonitor;
  quit: typeof quit;
} {
  return {
    state: readonly(state),
    init,
    dispose,
    refresh,
    toggleFullscreen,
    toggleAlwaysOnTop,
    moveToMonitor,
    quit,
  };
}
