/** KamraPMS 价牌相关类型（与 Rust `pms.rs` 的 camelCase 序列化一一对应）。 */

export interface HotelInfo {
  name: string;
  /** 已由 Rust 侧重写主机并下载为 data URL；无 Logo 或下载失败时为 null */
  logoDataUrl: string | null;
  currency: string;
}

export interface RoomRate {
  /** Room Type docname，匹配报价与房量的主键 */
  key: string;
  /** 展示名称 room_type_name */
  name: string;
  /** 当日含税总价（1 晚 / 2 成人 / 仅房费）；报价失败时为 null */
  price: number | null;
  currency: string;
  /** 实际可售房量（availability_calendar.cells[0].available） */
  available: number;
  priceError: string | null;
}

export interface BoardSnapshot {
  /** "live" = 来自 KamraPMS；"mock" = 仅开发预览使用的明确标记数据 */
  source: "live" | "mock";
  /** 取数成功时刻（Unix 毫秒） */
  fetchedAt: number;
  /** 营业日期 YYYY-MM-DD */
  businessDate: string;
  /** "pms" = 本次从 PMS 读取；"cache" = 沿用缓存；"local" = PMS 不可用时回退本机日期 */
  businessDateSource: "pms" | "cache" | "local";
  hotel: HotelInfo;
  rooms: RoomRate[];
}

export type PmsErrorKind =
  | "auth"
  | "forbidden"
  | "business"
  | "server"
  | "network"
  | "parse"
  | "config"
  | "busy"
  | "unconfigured"
  | "internal"
  | "unknown";

/** Rust 侧 `PmsError` 的序列化形态（invoke 抛出的错误对象）。 */
export interface PmsError {
  kind: PmsErrorKind | string;
  message: string;
}

export interface CredentialStatus {
  hasCredentials: boolean;
}

export interface TestStep {
  name: string;
  label: string;
  ok: boolean;
  detail: string;
}

export interface TestResult {
  ok: boolean;
  steps: TestStep[];
  property: string | null;
  hotelName: string | null;
  errorKind: string | null;
}

export type StockLevel = "ok" | "tight" | "soldout";
