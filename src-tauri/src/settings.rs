use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_store::StoreExt;

/// Tauri Store 文件名（与前端 `@tauri-apps/plugin-store` 的 `load('settings.json')` 一致）。
pub const STORE_FILE: &str = "settings.json";
pub const STORE_KEY: &str = "settings";

/// 非敏感配置。API Key / Secret 一律不在此结构中出现（只进 Windows Credential Manager）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
	/// PMS 服务地址（origin，不含结尾斜杠）
	pub pms_url: String,
	/// Kamra 物业名（Property docname），空串表示自动通过 `public_api.default_property` 解析
	pub property: String,
	/// 自动刷新间隔（秒）
	pub refresh_interval_secs: u64,
	/// 库存"紧张"上限：1..=tight_threshold 为紧张，0 为售罄，其余为充足
	pub tight_threshold: u32,
	/// 默认展示显示器索引偏好：Some(1)=第二显示器；None=主显示器；越界时回退主显示器
	pub preferred_monitor: Option<usize>,
	/// 窗口置顶
	pub always_on_top: bool,
	/// 全屏展示
	pub fullscreen: bool,
	/// 外观主题："auto"（按所在地日出/日落自动）| "light"（浅色，手动覆盖）| "dark"（深色，手动覆盖）
	pub theme_mode: String,
	/// 标题字体："default"（现有系统无衬线）| "kebao"（内置可画榜书 CN）
	pub title_font: String,
	/// 所在地纬度（自动主题计算日出/日落用；默认示例位置）
	pub latitude: f64,
	/// 所在地经度（东经为正）
	pub longitude: f64,
}

pub const DEFAULT_THEME_MODE: &str = "auto";
pub const DEFAULT_TITLE_FONT: &str = "default";
/// 默认坐标：示例位置（酒店所在地）
pub const DEFAULT_LATITUDE: f64 = 23.6848;
pub const DEFAULT_LONGITUDE: f64 = 113.0562;

impl Default for Settings {
	fn default() -> Self {
		Self {
			pms_url: "http://pms.example.local:8080".into(),
			property: String::new(),
			refresh_interval_secs: 60,
			tight_threshold: 2,
			preferred_monitor: Some(1),
			always_on_top: true,
			fullscreen: true,
			theme_mode: DEFAULT_THEME_MODE.into(),
			title_font: DEFAULT_TITLE_FONT.into(),
			latitude: DEFAULT_LATITUDE,
			longitude: DEFAULT_LONGITUDE,
		}
	}
}

impl Settings {
	pub fn sanitized(mut self) -> Self {
		self.pms_url = self.pms_url.trim().trim_end_matches('/').to_string();
		if self.pms_url.is_empty() {
			self.pms_url = Settings::default().pms_url;
		}
		self.property = self.property.trim().to_string();
		self.refresh_interval_secs = self.refresh_interval_secs.clamp(10, 3600);
		self.tight_threshold = self.tight_threshold.min(50);
		if !matches!(self.theme_mode.as_str(), "auto" | "light" | "dark") {
			self.theme_mode = DEFAULT_THEME_MODE.into();
		}
		if !matches!(self.title_font.as_str(), "default" | "kebao") {
			self.title_font = DEFAULT_TITLE_FONT.into();
		}
		if !self.latitude.is_finite() || !(-90.0..=90.0).contains(&self.latitude) {
			self.latitude = DEFAULT_LATITUDE;
		}
		if !self.longitude.is_finite() || !(-180.0..=180.0).contains(&self.longitude) {
			self.longitude = DEFAULT_LONGITUDE;
		}
		self
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn defaults_cover_new_appearance_fields() {
		let s = Settings::default().sanitized();
		assert_eq!(s.theme_mode, "auto");
		assert_eq!(s.title_font, "default");
		assert!((s.latitude - DEFAULT_LATITUDE).abs() < 1e-9);
		assert!((s.longitude - DEFAULT_LONGITUDE).abs() < 1e-9);
	}

	#[test]
	fn sanitized_rejects_unknown_theme_and_font_and_bad_coords() {
		let mut s = Settings::default();
		s.theme_mode = "neon".into();
		s.title_font = "comic".into();
		s.latitude = 123.0;
		s.longitude = f64::NAN;
		let c = s.sanitized();
		assert_eq!(c.theme_mode, "auto");
		assert_eq!(c.title_font, "default");
		assert!((c.latitude - DEFAULT_LATITUDE).abs() < 1e-9);
		assert!((c.longitude - DEFAULT_LONGITUDE).abs() < 1e-9);

		let mut ok = Settings::default();
		ok.theme_mode = "dark".into();
		ok.title_font = "kebao".into();
		ok.latitude = -33.87;
		ok.longitude = 151.21;
		let c2 = ok.sanitized();
		assert_eq!(c2.theme_mode, "dark");
		assert_eq!(c2.title_font, "kebao");
		assert!((c2.latitude + 33.87).abs() < 1e-9);
		assert!((c2.longitude - 151.21).abs() < 1e-9);
	}
}

/// 从 Tauri Store 读取配置；缺失或损坏时回退默认值，不阻塞启动。
pub fn load_settings(app: &AppHandle) -> Settings {
	match app.store(STORE_FILE) {
		Ok(store) => match store.get(STORE_KEY) {
			Some(value) => serde_json::from_value::<Settings>(value.clone())
				.map(Settings::sanitized)
				.unwrap_or_default(),
			None => Settings::default(),
		},
		Err(err) => {
			log::warn!("failed to open settings store: {err}");
			Settings::default()
		}
	}
}

/// 把配置写回 Tauri Store。
pub fn persist_settings(app: &AppHandle, settings: &Settings) -> Result<(), String> {
	let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
	let value = serde_json::to_value(settings).map_err(|e| e.to_string())?;
	store.set(STORE_KEY, value);
	store.save().map_err(|e| e.to_string())
}
