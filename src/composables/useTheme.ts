import { reactive, readonly, type DeepReadonly } from "vue";
import { getSunTimes } from "../services/appearance";
import { isTauriRuntime } from "../services/pms";
import type {
  AppSettings,
  ResolvedTheme,
  SunTimes,
  ThemeMode,
  TitleFont,
} from "../types/window";

export interface ThemeState {
  /** 设置中的主题模式：auto / light / dark */
  mode: ThemeMode;
  /** 实际生效的主题 */
  resolved: ResolvedTheme;
  /** "manual" = 手动 light/dark 覆盖自动；"auto" = 按日出/日落计算 */
  source: "manual" | "auto";
  /** 今日日出（HH:MM，本地时间）；未知时 null */
  sunrise: string | null;
  sunset: string | null;
  /** none | day（极昼）| night（极夜） */
  polar: string;
}

const state = reactive<ThemeState>({
  mode: "auto",
  resolved: "light",
  source: "auto",
  sunrise: null,
  sunset: null,
  polar: "none",
});

let latitude = 23.6848;
let longitude = 113.0562;
let timer: ReturnType<typeof setInterval> | null = null;
let appliedTitleFont: TitleFont | null = null;
let evalSeq = 0;

/** 浏览器离线预览（无 Tauri IPC）时支持 ?theme=dark|light 强制预览主题。 */
const previewOverride: ResolvedTheme | null = (() => {
  if (typeof window === "undefined" || isTauriRuntime()) return null;
  const raw = new URLSearchParams(window.location.search).get("theme");
  return raw === "dark" || raw === "light" ? raw : null;
})();

function parseMinutes(hhmm: string | null): number | null {
  if (!hhmm) return null;
  const m = /^(\d{1,2}):(\d{2})$/.exec(hhmm);
  if (!m) return null;
  return Number(m[1]) * 60 + Number(m[2]);
}

function localMinutes(date = new Date()): number {
  return date.getHours() * 60 + date.getMinutes();
}

/** 兜底：无法获得日出/日落时按 06:00–18:00 判断白天。 */
function fallbackIsDay(date = new Date()): boolean {
  const h = date.getHours();
  return h >= 6 && h < 18;
}

function applyThemeToDom(theme: ResolvedTheme): void {
  if (typeof document !== "undefined") {
    document.documentElement.dataset.theme = theme;
  }
}

/** 应用标题字体到根节点（CSS 通过 html[data-title-font] 切换 --font-display）。 */
export function applyTitleFont(font: TitleFont): void {
  if (appliedTitleFont === font) return;
  appliedTitleFont = font;
  if (typeof document !== "undefined") {
    document.documentElement.dataset.titleFont = font === "kebao" ? "kebao" : "default";
  }
}

async function fetchSunTimes(): Promise<SunTimes | null> {
  if (!isTauriRuntime()) return null;
  try {
    return await getSunTimes(latitude, longitude);
  } catch {
    return null;
  }
}

/**
 * 重新评估当前主题：
 * - 手动 light/dark：直接生效，覆盖自动选择；
 * - 自动：白天（日出 ≤ 现在 < 日落）浅色，夜晚深色；极昼浅色、极夜深色；
 *   无法取得日出/日落时按 06:00–18:00 兜底。
 */
async function evaluate(): Promise<void> {
  const seq = ++evalSeq;
  const mode = state.mode;
  const times = await fetchSunTimes();
  if (seq !== evalSeq) return; // 有更新的评估在进行，丢弃过期结果

  if (times) {
    state.sunrise = times.sunrise;
    state.sunset = times.sunset;
    state.polar = times.polar;
  } else {
    state.sunrise = null;
    state.sunset = null;
    state.polar = "none";
  }

  if (mode === "light" || mode === "dark") {
    state.source = "manual";
    state.resolved = mode;
    applyThemeToDom(state.resolved);
    syncTimer();
    return;
  }

  state.source = "auto";
  if (previewOverride) {
    state.resolved = previewOverride;
  } else if (times) {
    if (times.polar === "day") {
      state.resolved = "light";
    } else if (times.polar === "night") {
      state.resolved = "dark";
    } else {
      const rise = parseMinutes(times.sunrise);
      const set = parseMinutes(times.sunset);
      const now = localMinutes();
      if (rise === null || set === null) {
        state.resolved = fallbackIsDay() ? "light" : "dark";
      } else {
        state.resolved = now >= rise && now < set ? "light" : "dark";
      }
    }
  } else {
    state.resolved = fallbackIsDay() ? "light" : "dark";
  }
  applyThemeToDom(state.resolved);
  syncTimer();
}

/** 自动模式下每 30 秒重估一次（到点切换 / 跨日刷新日出日落）；手动模式不需要定时器。 */
function syncTimer(): void {
  const need = state.mode === "auto" && !previewOverride;
  if (need && timer === null) {
    timer = setInterval(() => {
      void evaluate();
    }, 30_000);
  } else if (!need && timer !== null) {
    clearInterval(timer);
    timer = null;
  }
}

/** 设置加载或变更时调用：同步主题模式与坐标，立即重新评估。 */
function applySettings(settings: AppSettings): void {
  state.mode = settings.themeMode;
  latitude = settings.latitude;
  longitude = settings.longitude;
  void evaluate();
}

function dispose(): void {
  if (timer !== null) {
    clearInterval(timer);
    timer = null;
  }
}

export function useTheme(): {
  state: DeepReadonly<ThemeState>;
  applySettings: typeof applySettings;
  evaluate: typeof evaluate;
  dispose: typeof dispose;
} {
  return {
    state: readonly(state),
    applySettings,
    evaluate,
    dispose,
  };
}
