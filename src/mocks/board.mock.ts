/**
 * ============================================================================
 * MOCK 数据 —— 仅供界面开发与浏览器预览（source 固定为 "mock"）。
 * 数值为演示用的示例数据（接口结构与实测 KamraPMS 2.8.9 对齐），**不是实时数据**：
 * 界面在 source === "mock" 时会显示「MOCK 数据 · 非实时」标记。
 * 正式运行（Tauri 内）永远走 Rust → KamraPMS 的真实接口，不读取本文件。
 * ============================================================================
 */
import type { BoardSnapshot, RoomRate } from "../types/pms";

interface MockRoomSeed {
  key: string;
  name: string;
  price: number;
  available: number;
}

const MOCK_SEED: readonly MockRoomSeed[] = [
  { key: "示例酒店-RT01", name: "特价房", price: 100, available: 2 },
  { key: "示例酒店-RT02", name: "标准大床房", price: 120, available: 6 },
  { key: "示例酒店-RT03", name: "豪华大床房", price: 140, available: 5 },
  { key: "示例酒店-RT04", name: "标准双床房", price: 160, available: 3 },
  { key: "示例酒店-RT05", name: "棋牌房", price: 180, available: 1 },
  { key: "示例酒店-RT06", name: "家庭房", price: 200, available: 0 },
  { key: "示例酒店-RT07", name: "三床房", price: 220, available: 4 },
];

/** 构造一份明确标记为 Mock 的价牌快照；`roomCount` 用于预览不同房型数量下的动态布局（最多 14 个）。 */
export function createMockSnapshot(roomCount = MOCK_SEED.length, now = Date.now()): BoardSnapshot {
  const count = Math.min(Math.max(1, Math.trunc(roomCount)), 14);
  const rooms: RoomRate[] = Array.from({ length: count }, (_, i) => {
    const seed = MOCK_SEED[i % MOCK_SEED.length] as MockRoomSeed;
    const round = Math.floor(i / MOCK_SEED.length);
    return {
      key: round === 0 ? seed.key : `${seed.key}-M${round + 1}`,
      name: round === 0 ? seed.name : `${seed.name} ${round + 1}号（示例）`,
      price: seed.price,
      currency: "CNY",
      available: seed.available,
      priceError: null,
    };
  });
  return {
    source: "mock",
    fetchedAt: now,
    businessDate: "2026-12-18",
    businessDateSource: "pms",
    hotel: {
      name: "示例酒店",
      // LOGO 置空以展示默认占位图形；浏览器预览时也避免外链图片
      logoDataUrl: null,
      currency: "CNY",
    },
    rooms,
  };
}
