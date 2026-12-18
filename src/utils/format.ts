import type { StockLevel } from "../types/pms";

const CURRENCY_SYMBOLS: Record<string, string> = {
  CNY: "¥",
  USD: "$",
  EUR: "€",
  GBP: "£",
  JPY: "¥",
  HKD: "HK$",
  TWD: "NT$",
  MOP: "MOP$",
  AUD: "A$",
  CAD: "C$",
  SGD: "S$",
  THB: "฿",
  INR: "₹",
  MYR: "RM",
  IDR: "Rp",
  SAR: "﷼",
  BRL: "R$",
};

/** 币种代码 → 展示符号（未知币种回退为「代码 + 空格」）。 */
export function currencySymbol(code: string): string {
  const normalized = code.trim().toUpperCase();
  if (!normalized) return "¥";
  return CURRENCY_SYMBOLS[normalized] ?? `${normalized} `;
}

/** 金额数字格式化：整数省略小数，否则保留两位；带千分位。 */
export function formatAmount(value: number): string {
  const rounded = Math.round(value * 100) / 100;
  const isInteger = Math.abs(rounded - Math.round(rounded)) < 1e-9;
  return new Intl.NumberFormat("zh-CN", {
    minimumFractionDigits: isInteger ? 0 : 2,
    maximumFractionDigits: 2,
  }).format(rounded);
}

export interface PriceParts {
  symbol: string;
  amount: string;
}

/** 拆出符号与数字，便于模板分别控制字号与基线。 */
export function formatPriceParts(price: number, currency: string): PriceParts {
  return { symbol: currencySymbol(currency), amount: formatAmount(price) };
}

const WEEKDAYS = ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"] as const;
const DATE_RE = /^(\d{4})-(\d{2})-(\d{2})$/;

/** `YYYY-MM-DD` → `YYYY年MM月DD日 星期X`；非法输入原样返回。 */
export function formatBusinessDate(date: string): string {
  const m = DATE_RE.exec(date);
  if (!m) return date;
  const year = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  const d = new Date(year, month - 1, day);
  if (d.getFullYear() !== year || d.getMonth() !== month - 1 || d.getDate() !== day) {
    return date;
  }
  return `${m[1]}年${m[2]}月${m[3]}日 ${WEEKDAYS[d.getDay()] ?? ""}`.trim();
}

function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n);
}

/** Unix 毫秒 → 本机时间 `HH:mm:ss`。 */
export function formatClock(ts: number): string {
  const d = new Date(ts);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;
}

/** Unix 毫秒 → 本机时间 `HH:mm`。 */
export function formatTimeShort(ts: number): string {
  const d = new Date(ts);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

/**
 * 库存状态分级：
 * - 0 间：已售罄
 * - 1..=tightThreshold 间：紧张
 * - 其余：充足
 */
export function stockLevel(available: number, tightThreshold: number): StockLevel {
  const count = Math.max(0, Math.trunc(available));
  if (count <= 0) return "soldout";
  const threshold = Math.max(0, Math.trunc(tightThreshold));
  return count <= threshold ? "tight" : "ok";
}

/** 库存状态文案：数量与状态同时显示。 */
export function stockLabel(level: StockLevel, available: number): string {
  const count = Math.max(0, Math.trunc(available));
  switch (level) {
    case "soldout":
      return "已售罄 · 0 间";
    case "tight":
      return `紧张 · 剩余 ${count} 间`;
    default:
      return `充足 · 剩余 ${count} 间`;
  }
}
