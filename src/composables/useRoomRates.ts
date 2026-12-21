import { reactive, readonly, type DeepReadonly } from "vue";
import { fetchBoard, isTauriRuntime } from "../services/pms";
import { getSettings } from "../services/window";
import { createMockSnapshot } from "../mocks/board.mock";
import { DEFAULT_SETTINGS, type AppSettings } from "../types/window";
import type { BoardSnapshot, PmsError } from "../types/pms";

export type ConnectionState = "connecting" | "online" | "offline" | "unconfigured";

interface RoomRatesState {
  /** 最近一次成功拉取的快照；刷新失败时保留旧值 */
  snapshot: BoardSnapshot | null;
  settings: AppSettings;
  /** 首次刷新是否已结束（成功或失败） */
  loaded: boolean;
  refreshing: boolean;
  connection: ConnectionState;
  /** 最近一次失败的可读原因（成功后清空） */
  lastError: string;
  lastErrorKind: string;
  /** 最近一次成功取数时刻（本机毫秒） */
  lastSuccessAt: number | null;
  consecutiveFailures: number;
  /** true = 浏览器预览 / 显式 Mock 模式（界面会显示 MOCK 标记，不请求 PMS） */
  mockMode: boolean;
}

const state = reactive<RoomRatesState>({
  snapshot: null,
  settings: { ...DEFAULT_SETTINGS },
  loaded: false,
  refreshing: false,
  connection: "connecting",
  lastError: "",
  lastErrorKind: "",
  lastSuccessAt: null,
  consecutiveFailures: 0,
  mockMode: false,
});

let started = false;
let inFlight = false;
let timer: ReturnType<typeof setInterval> | null = null;

/** invoke 抛出的错误归一化为 { kind, message }。 */
function normalizeError(err: unknown): PmsError {
  if (err && typeof err === "object") {
    const maybe = err as { kind?: unknown; message?: unknown };
    if (typeof maybe.kind === "string" && typeof maybe.message === "string") {
      return { kind: maybe.kind, message: maybe.message };
    }
    if (typeof maybe.message === "string") {
      return { kind: "unknown", message: maybe.message };
    }
  }
  return { kind: "unknown", message: typeof err === "string" ? err : "未知错误" };
}

function stopTimer(): void {
  if (timer !== null) {
    clearInterval(timer);
    timer = null;
  }
}

function startTimer(): void {
  stopTimer();
  const seconds = Math.min(Math.max(Math.trunc(state.settings.refreshIntervalSecs) || 60, 10), 3600);
  timer = setInterval(() => {
    void refresh(false);
  }, seconds * 1000);
}

function mockRoomCountFromLocation(): number {
  if (typeof window === "undefined") return 7;
  const raw = new URLSearchParams(window.location.search).get("rooms");
  const n = raw === null ? NaN : Number(raw);
  if (!Number.isFinite(n)) return 7;
  return Math.min(Math.max(Math.trunc(n), 1), 14);
}

function loadMock(): void {
  const snap = createMockSnapshot(mockRoomCountFromLocation());
  // 仅离线预览：?per=N 覆盖单页最大房型数，便于核对分页效果
  const params = new URLSearchParams(window.location.search);
  const perRaw = Number(params.get("per"));
  const perPage =
    Number.isFinite(perRaw) && perRaw >= 1
      ? Math.min(Math.trunc(perRaw), 20)
      : DEFAULT_SETTINGS.maxRoomsPerPage;
  // 仅离线预览：?checkout=HH:MM 覆盖退房钟点时间
  const checkoutRaw = (params.get("checkout") ?? "").trim();
  const checkoutTime = /^([01]?\d|2[0-3]):[0-5]\d$/.test(checkoutRaw)
    ? checkoutRaw.padStart(5, "0")
    : DEFAULT_SETTINGS.checkoutTime;
  state.snapshot = snap;
  state.settings = { ...DEFAULT_SETTINGS, maxRoomsPerPage: perPage, checkoutTime };
  state.connection = "online";
  state.lastSuccessAt = snap.fetchedAt;
  state.lastError = "";
  state.lastErrorKind = "";
  state.consecutiveFailures = 0;
  state.loaded = true;
}

/**
 * 拉取一次价牌数据。
 * - 同一时刻只允许一轮刷新（防并发）；
 * - 失败时保留最近一次成功的数据，仅更新连接状态与错误信息；
 * - `force = true` 时由 Rust 清空缓存做"重新连接"。
 */
async function refresh(force = false): Promise<void> {
  if (state.mockMode) {
    if (state.snapshot) {
      const now = Date.now();
      state.snapshot = { ...state.snapshot, fetchedAt: now };
      state.lastSuccessAt = now;
    }
    return;
  }
  if (inFlight) return;
  inFlight = true;
  state.refreshing = true;
  try {
    const snap = await fetchBoard(force);
    state.snapshot = snap;
    state.lastSuccessAt = Date.now();
    state.connection = "online";
    state.lastError = "";
    state.lastErrorKind = "";
    state.consecutiveFailures = 0;
  } catch (err) {
    const e = normalizeError(err);
    state.lastError = e.message;
    state.lastErrorKind = e.kind;
    state.consecutiveFailures += 1;
    state.connection = e.kind === "unconfigured" ? "unconfigured" : "offline";
  } finally {
    inFlight = false;
    state.refreshing = false;
    state.loaded = true;
  }
}

/** "重新连接 PMS"：清空 Rust 缓存后立即重拉。 */
async function reconnect(): Promise<void> {
  await refresh(true);
}

/** 采用新设置并重启定时器（不立即拉取）。 */
function applySettings(next: AppSettings): void {
  state.settings = { ...next };
  if (state.mockMode) return;
  startTimer();
}

/** 设置页保存后调用：重新读取设置、重启定时器并立即刷新（清缓存）。 */
async function onSettingsSaved(next?: AppSettings): Promise<void> {
  if (next) {
    applySettings(next);
  } else if (isTauriRuntime()) {
    try {
      applySettings(await getSettings());
    } catch {
      /* 读取失败时沿用内存中的设置 */
    }
  }
  await refresh(true);
}

/** 初始化：读取设置 → 启动定时器 → 立即首次拉取。须在展示页挂载后调用。 */
async function init(): Promise<void> {
  if (started) return;
  started = true;
  if (!isTauriRuntime() || import.meta.env.VITE_USE_MOCK === "1") {
    state.mockMode = true;
    loadMock();
    return;
  }
  try {
    state.settings = await getSettings();
  } catch {
    state.settings = { ...DEFAULT_SETTINGS };
  }
  startTimer();
  await refresh(false);
}

/** 停止定时任务（页面卸载 / 应用退出前调用）。 */
function dispose(): void {
  stopTimer();
  started = false;
}

export function useRoomRates(): {
  state: DeepReadonly<RoomRatesState>;
  init: typeof init;
  dispose: typeof dispose;
  refresh: typeof refresh;
  reconnect: typeof reconnect;
  applySettings: typeof applySettings;
  onSettingsSaved: typeof onSettingsSaved;
} {
  return {
    state: readonly(state),
    init,
    dispose,
    refresh,
    reconnect,
    applySettings,
    onSettingsSaved,
  };
}
