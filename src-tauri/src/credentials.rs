//! API 凭据存取：只进 Windows 凭据管理器（Credential Manager），
//! 不写配置文件、不落日志、不回传前端。

use keyring::Entry;

const SERVICE: &str = "kamra-priceboard";
const ACCOUNT: &str = "pms-api-token";

/// 保存 `api_key:api_secret` 到凭据管理器（同一条目覆盖写入）。
pub fn save_token(api_key: &str, api_secret: &str) -> Result<(), String> {
	let key = api_key.trim();
	let secret = api_secret.trim();
	if key.is_empty() || secret.is_empty() {
		return Err("API Key 与 API Secret 均不能为空".into());
	}
	if key.contains(':') {
		return Err("API Key 格式不正确（不应包含冒号）".into());
	}
	let entry = Entry::new(SERVICE, ACCOUNT).map_err(|e| format!("无法访问 Windows 凭据管理器：{e}"))?;
	entry
		.set_password(&format!("{key}:{secret}"))
		.map_err(|e| format!("写入 Windows 凭据管理器失败：{e}"))
}

/// 读取凭据；未保存时返回 `Ok(None)`，存储访问异常返回 `Err`。
pub fn load_token() -> Result<Option<(String, String)>, String> {
	let entry = Entry::new(SERVICE, ACCOUNT).map_err(|e| format!("无法访问 Windows 凭据管理器：{e}"))?;
	match entry.get_password() {
		Ok(raw) => match raw.split_once(':') {
			Some((key, secret)) if !key.is_empty() && !secret.is_empty() => {
				Ok(Some((key.to_string(), secret.to_string())))
			}
			_ => Ok(None),
		},
		Err(keyring::Error::NoEntry) => Ok(None),
		Err(e) => Err(format!("读取 Windows 凭据管理器失败：{e}")),
	}
}

/// 删除已保存的凭据；本就不存在时视为成功。
pub fn delete_token() -> Result<(), String> {
	let entry = Entry::new(SERVICE, ACCOUNT).map_err(|e| format!("无法访问 Windows 凭据管理器：{e}"))?;
	match entry.delete_credential() {
		Ok(()) => Ok(()),
		Err(keyring::Error::NoEntry) => Ok(()),
		Err(e) => Err(format!("删除凭据失败：{e}")),
	}
}

/// 是否已保存凭据（不返回内容）。
pub fn has_token() -> bool {
	matches!(load_token(), Ok(Some(_)))
}
