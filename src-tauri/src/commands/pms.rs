use serde::Serialize;
use tauri::State;

use crate::credentials;
use crate::pms::{self, BoardSnapshot, PmsError, PmsService};
use crate::settings;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialStatus {
	pub has_credentials: bool,
}

/// 是否已保存 API 凭据（只返回布尔值，绝不回传凭据内容）。
#[tauri::command]
pub fn pms_credential_status() -> CredentialStatus {
	CredentialStatus {
		has_credentials: credentials::has_token(),
	}
}

/// 保存 API 凭据到 Windows 凭据管理器，并清空 PMS 缓存。
#[tauri::command]
pub fn pms_save_credentials(
	service: State<'_, PmsService>,
	api_key: String,
	api_secret: String,
) -> Result<CredentialStatus, String> {
	credentials::save_token(&api_key, &api_secret)?;
	service.invalidate_all();
	Ok(CredentialStatus {
		has_credentials: true,
	})
}

/// 清除已保存的 API 凭据。
#[tauri::command]
pub fn pms_clear_credentials(service: State<'_, PmsService>) -> Result<CredentialStatus, String> {
	credentials::delete_token()?;
	service.invalidate_all();
	Ok(CredentialStatus {
		has_credentials: false,
	})
}

/// 连接测试：网络 → 凭据 → 物业。传入的 key/secret 仅用于本次测试，不落盘。
#[tauri::command]
pub async fn pms_test_connection(
	service: State<'_, PmsService>,
	pms_url: String,
	property: String,
	api_key: Option<String>,
	api_secret: Option<String>,
) -> Result<pms::TestResult, String> {
	Ok(
		pms::test_connection(
			service.client(),
			&pms_url,
			&property,
			api_key.as_deref(),
			api_secret.as_deref(),
		)
		.await,
	)
}

/// 拉取一次价牌快照。
/// `force = true`（"重新连接 PMS"）时先清空缓存再拉取。
#[tauri::command]
pub async fn pms_fetch_board(
	app: tauri::AppHandle,
	service: State<'_, PmsService>,
	force: Option<bool>,
) -> Result<BoardSnapshot, PmsError> {
	if force.unwrap_or(false) {
		service.invalidate_all();
	}
	let current = settings::load_settings(&app);
	service.fetch_board(&current).await
}
