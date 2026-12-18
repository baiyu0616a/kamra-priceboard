import { invoke } from "@tauri-apps/api/core";
import type {
  BoardSnapshot,
  CredentialStatus,
  TestResult,
} from "../types/pms";

/** 是否运行在 Tauri 容器内（浏览器预览时为 false，此时走明确标记的 Mock）。 */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** 拉取一次价牌快照；`force = true` 时先清空 Rust 侧缓存（重新连接 PMS）。 */
export function fetchBoard(force = false): Promise<BoardSnapshot> {
  return invoke<BoardSnapshot>("pms_fetch_board", { force });
}

/** 查询是否已保存 API 凭据（不返回凭据内容）。 */
export function credentialStatus(): Promise<CredentialStatus> {
  return invoke<CredentialStatus>("pms_credential_status");
}

/** 保存 API 凭据到 Windows 凭据管理器。 */
export function saveCredentials(apiKey: string, apiSecret: string): Promise<CredentialStatus> {
  return invoke<CredentialStatus>("pms_save_credentials", { apiKey, apiSecret });
}

/** 清除已保存的 API 凭据。 */
export function clearCredentials(): Promise<CredentialStatus> {
  return invoke<CredentialStatus>("pms_clear_credentials");
}

export interface TestConnectionInput {
  pmsUrl: string;
  property: string;
  /** 仅用于本次测试、不落盘；留空则使用已保存凭据 */
  apiKey?: string;
  apiSecret?: string;
}

/** 连接测试：网络可达 → 凭据有效 → 物业信息可读。 */
export function testConnection(input: TestConnectionInput): Promise<TestResult> {
  return invoke<TestResult>("pms_test_connection", {
    pmsUrl: input.pmsUrl,
    property: input.property,
    apiKey: input.apiKey && input.apiKey.trim() ? input.apiKey.trim() : null,
    apiSecret: input.apiSecret && input.apiSecret.trim() ? input.apiSecret.trim() : null,
  });
}
