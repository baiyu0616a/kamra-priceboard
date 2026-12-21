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
	/// 单页最多显示的房型数（默认 6）；房型数量超过该值或屏幕高度放不下时自动分页轮播
	pub max_rooms_per_page: u32,
	/// 退房钟点时间 `HH:MM`（24 小时制，默认 "12:00"）：仅用于在价牌页脚展示，不影响房价/房量取数
	pub checkout_time: String,
}

pub const DEFAULT_THEME_MODE: &str = "auto";
pub const DEFAULT_TITLE_FONT: &str = "default";
/// 默认坐标：示例位置（酒店所在地）
pub const DEFAULT_LATITUDE: f64 = 23.6848;
pub const DEFAULT_LONGITUDE: f64 = 113.0562;
/// 单页最大房型数：默认 6，允许 1..=20
pub const DEFAULT_MAX_ROOMS_PER_PAGE: u32 = 6;
pub const MAX_ROOMS_PER_PAGE_LIMIT: u32 = 20;
/// 退房钟点时间默认值（24 小时制 HH:MM），仅用于页脚展示
pub const DEFAULT_CHECKOUT_TIME: &str = "12:00";

/// 规范化退房钟点时间：接受 `H:MM` / `HH:MM`（也容忍前后空白），输出 `HH:MM`；
/// 非法（小时不在 00–23、分钟不在 00–59、格式不对）时回退默认 `12:00`。
pub fn normalize_checkout_time(raw: &str) -> String {
	let text = raw.trim();
	let mut parts = text.split(':');
	let (Some(h), Some(m), None) = (parts.next(), parts.next(), parts.next()) else {
		return DEFAULT_CHECKOUT_TIME.into();
	};
	if h.is_empty() || m.is_empty() || h.len() > 2 || m.len() > 2 {
		return DEFAULT_CHECKOUT_TIME.into();
	}
	if !h.chars().all(|c| c.is_ascii_digit()) || !m.chars().all(|c| c.is_ascii_digit()) {
		return DEFAULT_CHECKOUT_TIME.into();
	}
	let (Ok(hour), Ok(minute)) = (h.parse::<u32>(), m.parse::<u32>()) else {
		return DEFAULT_CHECKOUT_TIME.into();
	};
	if hour > 23 || minute > 59 {
		return DEFAULT_CHECKOUT_TIME.into();
	}
	format!("{hour:02}:{minute:02}")
}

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
			max_rooms_per_page: DEFAULT_MAX_ROOMS_PER_PAGE,
			checkout_time: DEFAULT_CHECKOUT_TIME.into(),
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
		// 0 或超界回退默认 6；其余钳制到 1..=20
		self.max_rooms_per_page = if self.max_rooms_per_page == 0 {
			DEFAULT_MAX_ROOMS_PER_PAGE
		} else {
			self.max_rooms_per_page.min(MAX_ROOMS_PER_PAGE_LIMIT)
		};
		self.checkout_time = normalize_checkout_time(&self.checkout_time);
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

	#[test]
	fn max_rooms_per_page_defaults_and_clamps() {
		// 默认 6
		assert_eq!(Settings::default().max_rooms_per_page, 6);
		assert_eq!(Settings::default().sanitized().max_rooms_per_page, 6);
		// 缺省字段（旧版本 settings.json 无该键）反序列化后取默认 6
		let legacy: Settings = serde_json::from_str(r#"{"pmsUrl":"http://pms.example.local:8080"}"#).unwrap();
		assert_eq!(legacy.max_rooms_per_page, 6);
		// 0 回退默认 6；超上限钳制到 20；合法值原样保留
		let mut s = Settings::default();
		s.max_rooms_per_page = 0;
		assert_eq!(s.sanitized().max_rooms_per_page, 6);
		let mut s2 = Settings::default();
		s2.max_rooms_per_page = 99;
		assert_eq!(s2.sanitized().max_rooms_per_page, 20);
		let mut s3 = Settings::default();
		s3.max_rooms_per_page = 3;
		assert_eq!(s3.sanitized().max_rooms_per_page, 3);
	}

	#[test]
	fn checkout_time_default_normalize_and_fallback() {
		// 默认 12:00；旧配置缺省该键时也取默认
		assert_eq!(Settings::default().checkout_time, "12:00");
		let legacy: Settings = serde_json::from_str(r#"{"pmsUrl":"http://pms.example.local:8080"}"#).unwrap();
		assert_eq!(legacy.checkout_time, "12:00");
		// 合法输入规范化
		assert_eq!(normalize_checkout_time("14:30"), "14:30");
		assert_eq!(normalize_checkout_time(" 8:05 "), "08:05");
		assert_eq!(normalize_checkout_time("9:5"), "09:05");
		assert_eq!(normalize_checkout_time("00:00"), "00:00");
		assert_eq!(normalize_checkout_time("23:59"), "23:59");
		// 非法输入回退 12:00
		for bad in ["", "abc", "24:00", "12:60", "-1:00", "12:00:00", "12", "12:", ":30", "1 2:00", "123:00"] {
			assert_eq!(normalize_checkout_time(bad), "12:00", "input {bad:?}");
		}
		// sanitized 链路
		let mut s = Settings::default();
		s.checkout_time = "13:45".into();
		assert_eq!(s.sanitized().checkout_time, "13:45");
		let mut bad = Settings::default();
		bad.checkout_time = "99:99".into();
		assert_eq!(bad.sanitized().checkout_time, "12:00");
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
