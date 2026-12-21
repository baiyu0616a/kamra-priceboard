/** 显示器信息（Rust `get_monitors` 返回，camelCase 与 serde 对齐）。 */
export interface MonitorInfo {
  index: number;
  name: string | null;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor: number;
  isPrimary: boolean;
  isCurrent: boolean;
}

/** 窗口运行期状态（Rust `get_window_state` 返回，并通过 `window-state-changed` 事件广播）。 */
export interface WindowState {
  fullscreen: boolean;
  alwaysOnTop: boolean;
  /** 持久化偏好：1 = 第二台显示器；null = 主显示器 */
  preferredMonitor: number | null;
  /** 当前实际目标显示器索引 */
  targetIndex: number | null;
  monitorCount: number;
  /** 窗口此刻实际所在显示器索引 */
  currentMonitorIndex: number | null;
  currentMonitorName: string | null;
}

/** 外观主题模式：auto = 按所在地日出/日落自动；light / dark = 手动覆盖自动。 */
export type ThemeMode = "auto" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

/** 标题字体：default = 现有系统无衬线；kebao = 内置「可画榜书 CN」。 */
export type TitleFont = "default" | "kebao";

/** 今日日出/日落（本地时间 HH:MM）；polar: none | day（极昼）| night（极夜）。 */
export interface SunTimes {
  date: string;
  sunrise: string | null;
  sunset: string | null;
  polar: string;
}

/** 非敏感配置（Tauri Store `settings.json` → key `settings`）。凭据不在此结构中。 */
export interface AppSettings {
  pmsUrl: string;
  property: string;
  refreshIntervalSecs: number;
  tightThreshold: number;
  preferredMonitor: number | null;
  alwaysOnTop: boolean;
  fullscreen: boolean;
  themeMode: ThemeMode;
  titleFont: TitleFont;
  latitude: number;
  longitude: number;
  /** 单页最多显示的房型数（默认 6）；超过该值或屏幕高度放不下时自动分页轮播 */
  maxRoomsPerPage: number;
  /** 退房钟点时间 HH:MM（24 小时制，默认 12:00）；仅用于价牌页脚展示，不影响取数 */
  checkoutTime: string;
}

export const DEFAULT_SETTINGS: Readonly<AppSettings> = Object.freeze({
  pmsUrl: "http://pms.example.local:8080",
  property: "",
  refreshIntervalSecs: 60,
  tightThreshold: 2,
  preferredMonitor: 1,
  alwaysOnTop: true,
  fullscreen: true,
  themeMode: "auto",
  titleFont: "default",
  latitude: 23.6848,
  longitude: 113.0562,
  maxRoomsPerPage: 6,
  checkoutTime: "12:00",
});
