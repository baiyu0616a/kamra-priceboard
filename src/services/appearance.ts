import { invoke } from "@tauri-apps/api/core";
import type { SunTimes } from "../types/window";

/** 计算所在地（纬度、经度）今日的日出/日落本地时间（Rust 本地算法，不访问网络）。 */
export function getSunTimes(latitude: number, longitude: number): Promise<SunTimes> {
  return invoke<SunTimes>("get_sun_times", { latitude, longitude });
}
