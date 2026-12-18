//! KamraPMS 数据层：所有 PMS 请求都在 Rust 侧经 reqwest 发出。
//!
//! 接口选型依据 `docs/phase1-api-mapping.md`（2026-12-18 在 KamraPMS 2.8.9 实测）：
//! - 酒店名/LGO/币种：`kamra.apps.property_profile`
//! - 房型与排序：`kamra.api.booking_options`
//! - 当日价格：`kamra.api.get_quote`（每房型一次，1 晚 / 2 成人 / 仅房费，取 `amount_after_tax`）
//! - 剩余房量：`kamra.api.availability_calendar`（`days=1`，取 `cells[0].available`）
//! - 营业日期：`kamra.api.front_desk_snapshot` → `business_date`（低频 + 缓存）

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::credentials;
use crate::settings::Settings;

const CONNECT_TIMEOUT_SECS: u64 = 5;
const REQUEST_TIMEOUT_SECS: u64 = 15;
const LOGO_TIMEOUT_SECS: u64 = 8;
const LOGO_MAX_BYTES: usize = 2 * 1024 * 1024;
const TTL_PROFILE: Duration = Duration::from_secs(600);
const TTL_ROOM_TYPES: Duration = Duration::from_secs(600);
const TTL_BUSINESS_DATE: Duration = Duration::from_secs(300);
const QUOTE_ADULTS: u32 = 2;
const QUOTE_CHILDREN: u32 = 0;

/// 统一错误结构：`kind` 供前端分支处理，`message` 为可读中文提示（不含任何凭据）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PmsError {
	pub kind: String,
	pub message: String,
}

impl PmsError {
	pub fn new(kind: &str, message: impl Into<String>) -> Self {
		Self {
			kind: kind.to_string(),
			message: message.into(),
		}
	}
}

/// 酒店品牌信息（来自 `property_profile`）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HotelInfo {
	pub name: String,
	pub logo_data_url: Option<String>,
	pub currency: String,
}

/// 单个房型的价牌数据。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoomRate {
	/// Room Type docname（匹配报价与房量的主键）
	pub key: String,
	/// 展示名称 `room_type_name`
	pub name: String,
	/// 当日含税总价（1 晚 / 2 成人 / 仅房费）；报价失败时为 None
	pub price: Option<f64>,
	pub currency: String,
	/// 实际可售房量 `availability_calendar.cells[0].available`
	pub available: u32,
	/// 单房型报价失败原因（不影响其他房型）
	pub price_error: Option<String>,
}

/// 一次刷新得到的完整价牌快照。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoardSnapshot {
	/// "live" = 来自 KamraPMS；"mock" 仅由前端开发模式使用
	pub source: String,
	/// 取数成功时刻（Unix 毫秒）
	pub fetched_at: u64,
	/// 营业日期 `YYYY-MM-DD`
	pub business_date: String,
	/// "pms" = 本次从 PMS 读取；"cache" = 沿用缓存的营业日期；"local" = PMS 不可用时回退本机日期
	pub business_date_source: String,
	pub hotel: HotelInfo,
	pub rooms: Vec<RoomRate>,
}

// ---------------------------------------------------------------------------
// 纯函数：URL / 日期 / 错误解析
// ---------------------------------------------------------------------------

/// 规范化 PMS 地址：去空白与结尾斜杠，必须以 http:// 或 https:// 开头。
pub fn normalize_base(raw: &str) -> Result<String, PmsError> {
	let trimmed = raw.trim().trim_end_matches('/');
	if trimmed.is_empty() {
		return Err(PmsError::new("config", "PMS 服务地址为空"));
	}
	let lower = trimmed.to_ascii_lowercase();
	if !(lower.starts_with("http://") || lower.starts_with("https://")) {
		return Err(PmsError::new(
			"config",
			"PMS 服务地址需以 http:// 或 https:// 开头",
		));
	}
	let rest = trimmed
		.splitn(2, "://")
		.nth(1)
		.unwrap_or_default();
	if rest.is_empty() || rest.starts_with('/') {
		return Err(PmsError::new("config", "PMS 服务地址缺少主机名"));
	}
	Ok(trimmed.to_string())
}

/// 把服务端返回的 Logo 地址重写到已配置的 PMS origin。
///
/// 实测（2.8.9）：`property_profile.logo_url` 的主机是服务端配置的站点地址
/// （如 `http://logo-host.example.internal:8080/files/x.png`），客户端不可达；同路径在配置的
/// PMS 地址下可直接公开访问，因此保留 path+query，只替换 scheme://host:port。
pub fn rewrite_logo_url(base: &str, logo: &str) -> Option<String> {
	let base = base.trim().trim_end_matches('/');
	let logo = logo.trim();
	if base.is_empty() || logo.is_empty() {
		return None;
	}
	if let Some(rest) = logo
		.strip_prefix("http://")
		.or_else(|| logo.strip_prefix("https://"))
	{
		let path = match rest.find('/') {
			Some(idx) => &rest[idx..],
			None => "/",
		};
		return Some(format!("{base}{path}"));
	}
	if logo.starts_with('/') {
		return Some(format!("{base}{logo}"));
	}
	Some(format!("{base}/{logo}"))
}

/// 校验并返回今天的本机日期 `YYYY-MM-DD`（仅在营业日期不可得时回退使用）。
pub fn local_today() -> String {
	chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()
}

/// 日期加天数；输入非法时返回 None。
pub fn add_days(date: &str, days: i64) -> Option<String> {
	let d = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
	let next = d.checked_add_signed(chrono::Duration::days(days))?;
	Some(next.format("%Y-%m-%d").to_string())
}

/// 校验 `YYYY-MM-DD` 是否为合法日期。
pub fn is_valid_date(s: &str) -> bool {
	s.len() == 10 && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

/// 去掉 Frappe 报错信息里的 HTML 标签并还原常见实体（先解码实体，再剥标签）。
pub fn strip_html(input: &str) -> String {
	let decoded = input
		.replace("&lt;", "<")
		.replace("&gt;", ">")
		.replace("&quot;", "\"")
		.replace("&#39;", "'")
		.replace("&amp;", "&");
	let mut out = String::with_capacity(decoded.len());
	let mut in_tag = false;
	for ch in decoded.chars() {
		match ch {
			'<' => in_tag = true,
			'>' => in_tag = false,
			_ if !in_tag => out.push(ch),
			_ => {}
		}
	}
	out.trim().trim_matches('"').trim().to_string()
}

/// 从 Frappe 错误响应体里提取可读消息（`_server_messages` → `exception` → `exc_type`）。
fn extract_frappe_error(body: Option<&Value>) -> Option<String> {
	let obj = body?.as_object()?;
	if let Some(raw) = obj.get("_server_messages").and_then(|v| v.as_str()) {
		if let Ok(list) = serde_json::from_str::<Vec<String>>(raw) {
			for item in list {
				if let Ok(inner) = serde_json::from_str::<Value>(&item) {
					if let Some(message) = inner.get("message").and_then(|m| m.as_str()) {
						let cleaned = strip_html(message);
						if !cleaned.is_empty() {
							return Some(cleaned);
						}
					}
				} else {
					let cleaned = strip_html(&item);
					if !cleaned.is_empty() {
						return Some(cleaned);
					}
				}
			}
		}
	}
	for key in ["exception", "message", "exc_type"] {
		if let Some(text) = obj.get(key).and_then(|v| v.as_str()) {
			let cleaned = strip_html(text);
			if !cleaned.is_empty() {
				return Some(cleaned);
			}
		}
	}
	None
}

/// 按 HTTP 状态码分类错误（不含任何响应头信息）。
pub fn classify_http_error(status: u16, body: Option<&Value>) -> PmsError {
	let detail = extract_frappe_error(body);
	match status {
		401 => PmsError::new(
			"auth",
			"API 凭据无效或已失效，请到设置页更新 API Key / API Secret",
		),
		403 => PmsError::new(
			"forbidden",
			detail.unwrap_or_else(|| "当前凭据无权访问该接口（scope 或角色不足）".into()),
		),
		400 | 404 | 417 | 418 => PmsError::new(
			"business",
			detail.unwrap_or_else(|| format!("PMS 业务校验失败（HTTP {status}）")),
		),
		500..=599 => PmsError::new(
			"server",
			format!(
				"PMS 服务异常（HTTP {status}）{}",
				detail.map(|d| format!("：{d}")).unwrap_or_default()
			),
		),
		_ => PmsError::new(
			"http",
			format!(
				"PMS 返回异常状态（HTTP {status}）{}",
				detail.map(|d| format!("：{d}")).unwrap_or_default()
			),
		),
	}
}

/// 当前 Unix 毫秒时间戳。
pub fn now_ms() -> u64 {
	SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.map(|d| d.as_millis() as u64)
		.unwrap_or(0)
}

// ---------------------------------------------------------------------------
// HTTP 客户端
// ---------------------------------------------------------------------------

pub struct PmsClient {
	http: reqwest::Client,
	logo_http: reqwest::Client,
}

impl PmsClient {
	pub fn new() -> Result<Self, PmsError> {
		let http = reqwest::Client::builder()
			.connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
			.timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
			.user_agent(concat!("KamraPriceBoard/", env!("CARGO_PKG_VERSION")))
			.build()
			.map_err(|e| PmsError::new("config", format!("HTTP 客户端初始化失败：{e}")))?;
		let logo_http = reqwest::Client::builder()
			.connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
			.timeout(Duration::from_secs(LOGO_TIMEOUT_SECS))
			.user_agent(concat!("KamraPriceBoard/", env!("CARGO_PKG_VERSION")))
			.build()
			.map_err(|e| PmsError::new("config", format!("HTTP 客户端初始化失败：{e}")))?;
		Ok(Self { http, logo_http })
	}

	/// 调用 Frappe 白名单方法，返回 `message` 载荷；非 2xx 按状态码分类。
	pub async fn call(
		&self,
		base: &str,
		token: Option<&(String, String)>,
		method: &str,
		body: &Value,
	) -> Result<Value, PmsError> {
		let url = format!("{}/api/method/{}", base.trim_end_matches('/'), method);
		let mut req = self
			.http
			.post(&url)
			.header("Accept", "application/json")
			.json(body);
		if let Some((key, secret)) = token {
			req = req.header("Authorization", format!("token {key}:{secret}"));
		}
		let resp = req.send().await.map_err(|e| {
			if e.is_timeout() {
				PmsError::new("network", "请求 PMS 超时，请检查网络或服务状态")
			} else {
				PmsError::new("network", "无法连接 PMS，请检查服务地址与网络")
			}
		})?;
		let status = resp.status().as_u16();
		let text = resp.text().await.unwrap_or_default();
		let parsed: Option<Value> = serde_json::from_str(&text).ok();
		if status == 200 {
			let value = parsed.ok_or_else(|| PmsError::new("parse", "PMS 返回了无法解析的响应"))?;
			return Ok(match value {
				Value::Object(ref map) if map.contains_key("message") => {
					map.get("message").cloned().unwrap_or(Value::Null)
				}
				other => other,
			});
		}
		Err(classify_http_error(status, parsed.as_ref()))
	}

	/// 下载 Logo 字节（公开静态文件，无需凭据）。
	async fn fetch_image(&self, url: &str) -> Option<String> {
		let resp = self.logo_http.get(url).send().await.ok()?;
		if !resp.status().is_success() {
			return None;
		}
		if let Some(len) = resp.content_length() {
			if len as usize > LOGO_MAX_BYTES {
				return None;
			}
		}
		let content_type = resp
			.headers()
			.get(reqwest::header::CONTENT_TYPE)
			.and_then(|v| v.to_str().ok())
			.unwrap_or("")
			.to_ascii_lowercase();
		if !content_type.starts_with("image/") {
			return None;
		}
		let bytes = resp.bytes().await.ok()?;
		if bytes.is_empty() || bytes.len() > LOGO_MAX_BYTES {
			return None;
		}
		let mime = content_type.split(';').next().unwrap_or("image/png").trim();
		let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
		Some(format!("data:{mime};base64,{b64}"))
	}
}

// ---------------------------------------------------------------------------
// 服务状态与缓存
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct RawRoomType {
	name: String,
	label: String,
}

#[derive(Default)]
struct PmsCache {
	property: Option<(String, String)>,
	profile: Option<(String, HotelInfo, Instant)>,
	room_types: Option<(String, Vec<RawRoomType>, Instant)>,
	business_date: Option<(String, String, Instant)>,
	logo: Option<(String, Option<String>)>,
}

pub struct PmsService {
	client: PmsClient,
	fetching: AtomicBool,
	cache: Mutex<PmsCache>,
}

impl PmsService {
	pub fn new() -> Self {
		let client = PmsClient::new().unwrap_or_else(|_| {
			// 构建失败几乎不可能；兜底用一个最小客户端，错误会在请求时暴露
			PmsClient {
				http: reqwest::Client::new(),
				logo_http: reqwest::Client::new(),
			}
		});
		Self {
			client,
			fetching: AtomicBool::new(false),
			cache: Mutex::new(PmsCache::default()),
		}
	}

	/// 复用同一 HTTP 客户端（连接测试用）。
	pub fn client(&self) -> &PmsClient {
		&self.client
	}

	/// 清空全部缓存（凭据/地址/偏好变更或"重新连接 PMS"时调用）。
	pub fn invalidate_all(&self) {
		if let Ok(mut c) = self.cache.lock() {
			*c = PmsCache::default();
		}
	}

	fn cache_key(base: &str, property: &str) -> String {
		format!("{base}|{property}")
	}

	/// 拉取一次完整价牌快照（带缓存与并发保护）。
	pub async fn fetch_board(&self, settings: &Settings) -> Result<BoardSnapshot, PmsError> {
		if self
			.fetching
			.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
			.is_err()
		{
			return Err(PmsError::new("busy", "正在刷新中"));
		}
		let _guard = FetchGuard(&self.fetching);
		let token = credentials::load_token()
			.map_err(|e| PmsError::new("config", e))?
			.ok_or_else(|| {
				PmsError::new(
					"unconfigured",
					"尚未配置 API 凭据，请在设置页填写 API Key 与 API Secret",
				)
			})?;
		let base = normalize_base(&settings.pms_url)?;
		self.fetch_board_inner(&base, &token, &settings.property).await
	}

	async fn fetch_board_inner(
		&self,
		base: &str,
		token: &(String, String),
		configured_property: &str,
	) -> Result<BoardSnapshot, PmsError> {
		// 1. 物业名：设置页配置 → 缓存 → 公开接口 default_property
		let property = self
			.resolve_property(base, token, configured_property)
			.await?;

		// 2. 酒店品牌信息（缓存 TTL 10 分钟；失败时允许使用过期缓存）
		let hotel = self.fetch_profile(base, token, &property).await?;

		// 3. 营业日期（缓存 TTL 5 分钟；失败时回退缓存，再回退本机日期）
		let (business_date, business_date_source) = self.fetch_business_date(base, token, &property).await;
		let check_out = add_days(&business_date, 1).unwrap_or_else(|| business_date.clone());

		// 4. 房型清单（缓存 TTL 10 分钟；顺序即 PMS 排序 base_price asc）
		let room_types = self.fetch_room_types(base, token, &property).await?;

		// 5. 剩余房量：availability_calendar（每晚真实可售；失败则本次刷新失败，前端保留上次数据）
		let availability = self
			.fetch_availability(base, token, &property, &business_date)
			.await?;

		// 6. 逐房型报价：单房型失败只影响该房型；若全部因认证失败则整体失败
		let mut rooms: Vec<RoomRate> = Vec::with_capacity(room_types.len());
		let mut auth_failures = 0usize;
		let mut quote_attempts = 0usize;
		for rt in &room_types {
			let available = availability
				.iter()
				.find(|(key, _)| key == &rt.name)
				.map(|(_, n)| *n)
				.unwrap_or(0);
			let body = json!({
				"property": property,
				"room_type": rt.name,
				"check_in_date": business_date,
				"check_out_date": check_out,
				"adults": QUOTE_ADULTS,
				"children": QUOTE_CHILDREN,
			});
			quote_attempts += 1;
			match self.client.call(base, Some(token), "kamra.api.get_quote", &body).await {
				Ok(quote) => {
					let price = quote.get("amount_after_tax").and_then(|v| v.as_f64());
					let currency = quote
						.get("currency")
						.and_then(|v| v.as_str())
						.map(|s| s.to_string())
						.filter(|s| !s.is_empty())
						.unwrap_or_else(|| hotel.currency.clone());
					rooms.push(RoomRate {
						key: rt.name.clone(),
						name: rt.label.clone(),
						price,
						currency,
						available,
						price_error: if price.is_some() {
							None
						} else {
							Some("报价响应缺少金额字段".into())
						},
					});
				}
				Err(err) => {
					if err.kind == "auth" {
						auth_failures += 1;
					}
					rooms.push(RoomRate {
						key: rt.name.clone(),
						name: rt.label.clone(),
						price: None,
						currency: hotel.currency.clone(),
						available,
						price_error: Some(err.message),
					});
				}
			}
		}
		if quote_attempts > 0 && auth_failures == quote_attempts {
			return Err(PmsError::new(
				"auth",
				"API 凭据无效或已失效，请到设置页更新 API Key / API Secret",
			));
		}

		Ok(BoardSnapshot {
			source: "live".into(),
			fetched_at: now_ms(),
			business_date,
			business_date_source,
			hotel,
			rooms,
		})
	}

	async fn resolve_property(
		&self,
		base: &str,
		token: &(String, String),
		configured: &str,
	) -> Result<String, PmsError> {
		let configured = configured.trim();
		if !configured.is_empty() {
			return Ok(configured.to_string());
		}
		if let Ok(c) = self.cache.lock() {
			if let Some((cached_base, prop)) = &c.property {
				if cached_base == base {
					return Ok(prop.clone());
				}
			}
		}
		let prop = self
			.client
			.call(base, Some(token), "kamra.public_api.default_property", &json!({}))
			.await?
			.as_str()
			.map(|s| s.trim().to_string())
			.filter(|s| !s.is_empty())
			.ok_or_else(|| PmsError::new("business", "无法从 PMS 解析默认物业，请在设置页填写物业名称"))?;
		if let Ok(mut c) = self.cache.lock() {
			c.property = Some((base.to_string(), prop.clone()));
		}
		Ok(prop)
	}

	async fn fetch_profile(
		&self,
		base: &str,
		token: &(String, String),
		property: &str,
	) -> Result<HotelInfo, PmsError> {
		let key = Self::cache_key(base, property);
		let now = Instant::now();
		let stale: Option<HotelInfo> = {
			let cache = self
				.cache
				.lock()
				.map_err(|_| PmsError::new("internal", "缓存锁异常"))?;
			match &cache.profile {
				Some((k, info, at)) if k == &key => {
					if now.duration_since(*at) < TTL_PROFILE {
						return Ok(info.clone());
					}
					Some(info.clone())
				}
				_ => None,
			}
		};
		let body = json!({ "property": property });
		let profile = self
			.client
			.call(base, Some(token), "kamra.apps.property_profile", &body)
			.await;
		let info = match profile {
			Ok(v) => {
				let name = v
					.get("name")
					.and_then(|x| x.as_str())
					.or_else(|| v.get("property").and_then(|x| x.as_str()))
					.unwrap_or(property)
					.trim()
					.to_string();
				let currency = v
					.get("currency")
					.and_then(|x| x.as_str())
					.unwrap_or("")
					.trim()
					.to_string();
				let raw_logo = v
					.get("logo_url")
					.and_then(|x| x.as_str())
					.map(|s| s.trim().to_string())
					.filter(|s| !s.is_empty());
				let logo_data_url = self.resolve_logo(base, raw_logo).await;
				HotelInfo {
					name,
					logo_data_url,
					currency,
				}
			}
			Err(err) => {
				if let Some(prev) = stale {
					log::warn!("property_profile failed ({err:?}), using cached profile");
					return Ok(prev);
				}
				return Err(err);
			}
		};
		if let Ok(mut cache) = self.cache.lock() {
			cache.profile = Some((key, info.clone(), now));
		}
		Ok(info)
	}

	async fn resolve_logo(&self, base: &str, raw_logo: Option<String>) -> Option<String> {
		let raw = raw_logo?;
		let url = rewrite_logo_url(base, &raw)?;
		if let Ok(cache) = self.cache.lock() {
			if let Some((cached_url, data)) = &cache.logo {
				if cached_url == &url {
					return data.clone();
				}
			}
		}
		let data = self.client.fetch_image(&url).await;
		if let Ok(mut cache) = self.cache.lock() {
			cache.logo = Some((url, data.clone()));
		}
		data
	}

	async fn fetch_business_date(
		&self,
		base: &str,
		token: &(String, String),
		property: &str,
	) -> (String, String) {
		let now = Instant::now();
		let cached: Option<(String, bool)> = {
			match self.cache.lock() {
				Ok(cache) => match &cache.business_date {
					Some((prop, date, at)) if prop == property => {
						Some((date.clone(), now.duration_since(*at) < TTL_BUSINESS_DATE))
					}
					_ => None,
				},
				Err(_) => None,
			}
		};
		if let Some((date, fresh)) = &cached {
			if *fresh {
				return (date.clone(), "cache".into());
			}
		}
		let body = json!({ "property": property });
		match self
			.client
			.call(base, Some(token), "kamra.api.front_desk_snapshot", &body)
			.await
		{
			Ok(v) => {
				let date = v
					.get("business_date")
					.and_then(|x| x.as_str())
					.map(|s| s.trim().to_string())
					.filter(|s| is_valid_date(s));
				match date {
					Some(date) => {
						if let Ok(mut cache) = self.cache.lock() {
							cache.business_date = Some((property.to_string(), date.clone(), now));
						}
						(date, "pms".into())
					}
					None => self.business_date_fallback(cached),
				}
			}
			Err(err) => {
				log::warn!("business_date fetch failed: {err:?}");
				self.business_date_fallback(cached)
			}
		}
	}

	fn business_date_fallback(&self, cached: Option<(String, bool)>) -> (String, String) {
		match cached {
			Some((date, _)) => (date, "cache".into()),
			None => (local_today(), "local".into()),
		}
	}

	async fn fetch_room_types(
		&self,
		base: &str,
		token: &(String, String),
		property: &str,
	) -> Result<Vec<RawRoomType>, PmsError> {
		let key = Self::cache_key(base, property);
		let now = Instant::now();
		let stale: Option<Vec<RawRoomType>> = {
			let cache = self
				.cache
				.lock()
				.map_err(|_| PmsError::new("internal", "缓存锁异常"))?;
			match &cache.room_types {
				Some((k, list, at)) if k == &key => {
					if now.duration_since(*at) < TTL_ROOM_TYPES {
						return Ok(list.clone());
					}
					Some(list.clone())
				}
				_ => None,
			}
		};
		let body = json!({ "property": property });
		let res = self
			.client
			.call(base, Some(token), "kamra.api.booking_options", &body)
			.await;
		let list = match res {
			Ok(v) => parse_room_types(&v),
			Err(err) => {
				if let Some(prev) = stale {
					log::warn!("booking_options failed ({err:?}), using cached room types");
					return Ok(prev);
				}
				return Err(err);
			}
		};
		if let Ok(mut cache) = self.cache.lock() {
			cache.room_types = Some((key, list.clone(), now));
		}
		Ok(list)
	}

	async fn fetch_availability(
		&self,
		base: &str,
		token: &(String, String),
		property: &str,
		business_date: &str,
	) -> Result<Vec<(String, u32)>, PmsError> {
		let body = json!({
			"property": property,
			"start_date": business_date,
			"days": 1,
		});
		let v = self
			.client
			.call(base, Some(token), "kamra.api.availability_calendar", &body)
			.await?;
		Ok(parse_availability(&v, business_date))
	}
}

/// 并发保护：离开作用域时自动释放 fetching 标志。
struct FetchGuard<'a>(&'a AtomicBool);
impl Drop for FetchGuard<'_> {
	fn drop(&mut self) {
		self.0.store(false, Ordering::SeqCst);
	}
}

fn parse_room_types(v: &Value) -> Vec<RawRoomType> {
	v.get("room_types")
		.and_then(|x| x.as_array())
		.map(|arr| {
			arr.iter()
				.filter_map(|rt| {
					let name = rt.get("name").and_then(|x| x.as_str())?.trim().to_string();
					if name.is_empty() {
						return None;
					}
					let label = rt
						.get("room_type_name")
						.and_then(|x| x.as_str())
						.map(|s| s.trim().to_string())
						.filter(|s| !s.is_empty())
						.unwrap_or_else(|| name.clone());
					Some(RawRoomType { name, label })
				})
				.collect()
		})
		.unwrap_or_default()
}

/// 从 `availability_calendar` 响应中提取每个房型在目标营业日的可售房量。
fn parse_availability(v: &Value, business_date: &str) -> Vec<(String, u32)> {
	let Some(arr) = v.get("room_types").and_then(|x| x.as_array()) else {
		return Vec::new();
	};
	arr.iter()
		.filter_map(|rt| {
			let key = rt.get("room_type").and_then(|x| x.as_str())?.to_string();
			let cells = rt.get("cells").and_then(|x| x.as_array())?;
			let cell = cells
				.iter()
				.find(|c| c.get("date").and_then(|d| d.as_str()) == Some(business_date))
				.or_else(|| cells.first())?;
			let available = cell
				.get("available")
				.and_then(|x| x.as_u64())
				.unwrap_or(0)
				.min(u32::MAX as u64) as u32;
			Some((key, available))
		})
		.collect()
}

// ---------------------------------------------------------------------------
// 连接测试
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestStep {
	pub name: String,
	pub label: String,
	pub ok: bool,
	pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
	pub ok: bool,
	pub steps: Vec<TestStep>,
	pub property: Option<String>,
	pub hotel_name: Option<String>,
	pub error_kind: Option<String>,
}

/// 连接测试：网络可达 → 凭据有效（whoami）→ 物业存在且可读（property_profile）。
/// 传入的 api_key/api_secret 仅用于本次测试，不落盘；为空时使用已保存凭据。
pub async fn test_connection(
	client: &PmsClient,
	pms_url: &str,
	property: &str,
	api_key: Option<&str>,
	api_secret: Option<&str>,
) -> TestResult {
	let mut steps: Vec<TestStep> = Vec::new();
	let mut property_out: Option<String> = None;
	let mut hotel_name: Option<String> = None;
	let mut error_kind: Option<String> = None;

	let base = match normalize_base(pms_url) {
		Ok(b) => b,
		Err(err) => {
			error_kind = Some(err.kind.clone());
			steps.push(TestStep {
				name: "network".into(),
				label: "服务地址".into(),
				ok: false,
				detail: err.message,
			});
			return finish(steps, property_out, hotel_name, error_kind);
		}
	};

	// 1. 网络可达
	match client.call(&base, None, "frappe.ping", &json!({})).await {
		Ok(v) => steps.push(TestStep {
			name: "network".into(),
			label: "网络连接".into(),
			ok: true,
			detail: format!("PMS 可达（{}）", v.as_str().unwrap_or("ok")),
		}),
		Err(err) => {
			error_kind = Some(err.kind.clone());
			steps.push(TestStep {
				name: "network".into(),
				label: "网络连接".into(),
				ok: false,
				detail: err.message,
			});
			return finish(steps, property_out, hotel_name, error_kind);
		}
	}

	// 2. 凭据有效
	let inline = api_key.map(|s| s.trim()).filter(|s| !s.is_empty());
	let inline_secret = api_secret.map(|s| s.trim()).filter(|s| !s.is_empty());
	let token: Option<(String, String)> = match (inline, inline_secret) {
		(Some(k), Some(s)) => Some((k.to_string(), s.to_string())),
		_ => match credentials::load_token() {
			Ok(t) => t,
			Err(e) => {
				error_kind = Some("config".into());
				steps.push(TestStep {
					name: "auth".into(),
					label: "API 凭据".into(),
					ok: false,
					detail: e,
				});
				return finish(steps, property_out, hotel_name, error_kind);
			}
		},
	};
	let Some(token) = token else {
		error_kind = Some("unconfigured".into());
		steps.push(TestStep {
			name: "auth".into(),
			label: "API 凭据".into(),
			ok: false,
			detail: "尚未填写或保存 API Key / API Secret".into(),
		});
		return finish(steps, property_out, hotel_name, error_kind);
	};

	match client
		.call(&base, Some(&token), "kamra.api.whoami", &json!({}))
		.await
	{
		Ok(v) => {
			let user = v.get("user").and_then(|x| x.as_str()).unwrap_or("");
			if user.is_empty() || user == "Guest" {
				error_kind = Some("auth".into());
				steps.push(TestStep {
					name: "auth".into(),
					label: "API 凭据".into(),
					ok: false,
					detail: "凭据未被接受（返回访客身份）".into(),
				});
				return finish(steps, property_out, hotel_name, error_kind);
			}
			steps.push(TestStep {
				name: "auth".into(),
				label: "API 凭据".into(),
				ok: true,
				detail: format!("凭据有效（身份：{user}）"),
			});
		}
		Err(err) => {
			error_kind = Some(err.kind.clone());
			steps.push(TestStep {
				name: "auth".into(),
				label: "API 凭据".into(),
				ok: false,
				detail: err.message,
			});
			return finish(steps, property_out, hotel_name, error_kind);
		}
	}

	// 3. 物业
	let prop = if property.trim().is_empty() {
		match client
			.call(
				&base,
				Some(&token),
				"kamra.public_api.default_property",
				&json!({}),
			)
			.await
		{
			Ok(v) => v.as_str().unwrap_or("").trim().to_string(),
			Err(err) => {
				error_kind = Some(err.kind.clone());
				steps.push(TestStep {
					name: "property".into(),
					label: "物业信息".into(),
					ok: false,
					detail: format!("无法解析默认物业：{}", err.message),
				});
				return finish(steps, property_out, hotel_name, error_kind);
			}
		}
	} else {
		property.trim().to_string()
	};
	if prop.is_empty() {
		error_kind = Some("business".into());
		steps.push(TestStep {
			name: "property".into(),
			label: "物业信息".into(),
			ok: false,
			detail: "PMS 未返回物业名，请在设置页填写物业名称".into(),
		});
		return finish(steps, property_out, hotel_name, error_kind);
	}
	property_out = Some(prop.clone());

	match client
		.call(
			&base,
			Some(&token),
			"kamra.apps.property_profile",
			&json!({ "property": prop }),
		)
		.await
	{
		Ok(v) => {
			let name = v
				.get("name")
				.and_then(|x| x.as_str())
				.unwrap_or(&prop)
				.to_string();
			let currency = v
				.get("currency")
				.and_then(|x| x.as_str())
				.unwrap_or("");
			hotel_name = Some(name.clone());
			steps.push(TestStep {
				name: "property".into(),
				label: "物业信息".into(),
				ok: true,
				detail: format!("物业：{name}（{prop}）· 币种 {currency}"),
			});
		}
		Err(err) => {
			error_kind = Some(err.kind.clone());
			steps.push(TestStep {
				name: "property".into(),
				label: "物业信息".into(),
				ok: false,
				detail: err.message,
			});
		}
	}

	finish(steps, property_out, hotel_name, error_kind)
}

fn finish(
	steps: Vec<TestStep>,
	property: Option<String>,
	hotel_name: Option<String>,
	error_kind: Option<String>,
) -> TestResult {
	let ok = !steps.is_empty() && steps.iter().all(|s| s.ok);
	TestResult {
		ok,
		steps,
		property,
		hotel_name,
		error_kind: if ok { None } else { error_kind },
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn normalize_base_rules() {
		assert_eq!(
			normalize_base(" http://pms.example.local:8080/ ").unwrap(),
			"http://pms.example.local:8080"
		);
		assert_eq!(
			normalize_base("https://pms.example.com").unwrap(),
			"https://pms.example.com"
		);
		assert!(normalize_base("").is_err());
		assert!(normalize_base("pms.example.local:8080").is_err());
		assert!(normalize_base("http://").is_err());
	}

	#[test]
	fn logo_url_rewrites_host_to_configured_origin() {
		// 实测 2.8.9 返回值：主机为服务端站点配置地址，客户端不可达
		assert_eq!(
			rewrite_logo_url(
				"http://pms.example.local:8080",
				"http://logo-host.example.internal:8080/files/logo.png"
			)
			.unwrap(),
			"http://pms.example.local:8080/files/logo.png"
		);
		assert_eq!(
			rewrite_logo_url("http://pms.local:8080/", "/files/a.png").unwrap(),
			"http://pms.local:8080/files/a.png"
		);
		assert_eq!(
			rewrite_logo_url("http://pms.local:8080", "files/a.png").unwrap(),
			"http://pms.local:8080/files/a.png"
		);
		assert_eq!(rewrite_logo_url("http://pms.local:8080", ""), None);
		assert_eq!(
			rewrite_logo_url("http://pms.local:8080", "https://cdn.example.com/x.png?w=64").unwrap(),
			"http://pms.local:8080/x.png?w=64"
		);
	}

	#[test]
	fn date_helpers() {
		assert_eq!(add_days("2026-12-18", 1).unwrap(), "2026-12-19");
		assert_eq!(add_days("2026-12-31", 1).unwrap(), "2027-01-01");
		assert_eq!(add_days("2024-02-28", 1).unwrap(), "2024-02-29");
		assert_eq!(add_days("2026-02-28", 1).unwrap(), "2026-03-01");
		assert!(add_days("not-a-date", 1).is_none());
		assert!(is_valid_date("2026-12-18"));
		assert!(!is_valid_date("2026-13-40"));
		assert!(!is_valid_date("2026-12-18T00:00:00"));
	}

	#[test]
	fn html_is_stripped_from_frappe_errors() {
		assert_eq!(
			strip_html("<p>You are not permitted to access this resource. Login to access</p>"),
			"You are not permitted to access this resource. Login to access"
		);
		assert_eq!(
			strip_html("Online booking is not enabled for this property."),
			"Online booking is not enabled for this property."
		);
		assert_eq!(strip_html("&lt;b&gt;x&lt;/b&gt; &amp; y"), "x & y");
	}

	#[test]
	fn frappe_error_extraction_and_classification() {
		let body = json!({
			"exc_type": "ValidationError",
			"_server_messages": "[\"{\\\"message\\\":\\\"<p>Online booking is not enabled for this property.</p>\\\",\\\"title\\\":\\\"Message\\\"}\"]"
		});
		assert_eq!(
			extract_frappe_error(Some(&body)).unwrap(),
			"Online booking is not enabled for this property."
		);
		let e401 = classify_http_error(401, Some(&json!({"exc_type": "AuthenticationError"})));
		assert_eq!(e401.kind, "auth");
		let e403 = classify_http_error(403, Some(&body));
		assert_eq!(e403.kind, "forbidden");
		assert_eq!(
			e403.message,
			"Online booking is not enabled for this property."
		);
		let e417 = classify_http_error(417, Some(&body));
		assert_eq!(e417.kind, "business");
		assert_eq!(classify_http_error(502, None).kind, "server");
		assert_eq!(classify_http_error(418, None).kind, "business");
		assert_eq!(classify_http_error(302, None).kind, "http");
	}

	#[test]
	fn parses_room_types_and_availability() {
		let bo = json!({
			"room_types": [
				{"name": "示例酒店-RT01", "room_type_name": "特价房", "base_price": 100.0},
				{"name": "示例酒店-RT02", "room_type_name": "标准大床房", "base_price": 120.0},
				{"name": "", "room_type_name": "坏数据"},
				"not-an-object"
			]
		});
		let rts = parse_room_types(&bo);
		assert_eq!(rts.len(), 2);
		assert_eq!(rts[0].name, "示例酒店-RT01");
		assert_eq!(rts[0].label, "特价房");

		let cal = json!({
			"room_types": [
				{"room_type": "示例酒店-RT01", "cells": [{"date": "2026-12-18", "available": 2}]},
				{"room_type": "示例酒店-RT02", "cells": [{"date": "2026-12-19", "available": 9}, {"date": "2026-12-18", "available": 5}]},
				{"room_type": "示例酒店-RT06", "cells": [{"date": "2026-12-18", "available": 0}]}
			]
		});
		let av = parse_availability(&cal, "2026-12-18");
		assert_eq!(
			av,
			vec![
				("示例酒店-RT01".to_string(), 2),
				("示例酒店-RT02".to_string(), 5),
				("示例酒店-RT06".to_string(), 0),
			]
		);
	}

	#[test]
	fn parses_live_quote_shape() {
		let quote = json!({
			"amount_after_tax": 100.0, "currency": "CNY", "nights": 1,
			"nightly": [{"date": "2026-12-18", "rate": 100.0, "gst_rate": 0.0}]
		});
		assert_eq!(quote.get("amount_after_tax").and_then(|v| v.as_f64()), Some(100.0));
	}

	// 冒烟/联调辅助：临时把环境变量里的凭据写入凭据管理器（跑完请执行 live_clear_token）
	#[test]
	#[ignore = "manual smoke helper: seeds credentials into Windows Credential Manager"]
	fn live_seed_token() {
		let key = std::env::var("KAMRA_TEST_KEY").expect("KAMRA_TEST_KEY env required");
		let secret = std::env::var("KAMRA_TEST_SECRET").expect("KAMRA_TEST_SECRET env required");
		credentials::save_token(&key, &secret).unwrap();
		println!("token seeded");
	}

	#[test]
	#[ignore = "manual smoke helper: removes stored credentials"]
	fn live_clear_token() {
		credentials::delete_token().unwrap();
		println!("token cleared");
	}

	// 实网测试：需要环境变量 KAMRA_TEST_KEY / KAMRA_TEST_SECRET（可选 KAMRA_TEST_URL）
	// 运行：cargo test live_fetch_board -- --ignored --nocapture
	// 注意：测试期间会临时写入凭据管理器条目，结束后恢复原值。
	#[test]
	#[ignore = "requires live KamraPMS credentials via env"]
	fn live_fetch_board() {
		let url = std::env::var("KAMRA_TEST_URL").unwrap_or_else(|_| "http://pms.example.local:8080".into());
		let key = std::env::var("KAMRA_TEST_KEY").expect("KAMRA_TEST_KEY env required");
		let secret = std::env::var("KAMRA_TEST_SECRET").expect("KAMRA_TEST_SECRET env required");
		tauri::async_runtime::block_on(async {
			let client = PmsClient::new().unwrap();
			let test = test_connection(&client, &url, "", Some(&key), Some(&secret)).await;
			assert!(test.ok, "test_connection failed: {test:?}");
			println!("test_connection: ok, property={:?}, hotel={:?}", test.property, test.hotel_name);

			let previous = credentials::load_token().ok().flatten();
			credentials::save_token(&key, &secret).unwrap();
			let service = PmsService::new();
			let mut settings = Settings::default();
			settings.pms_url = url.clone();
			let result = service.fetch_board(&settings).await;

			// 恢复原凭据状态，避免污染本机
			match previous {
				Some((k, s)) => {
					let _ = credentials::save_token(&k, &s);
				}
				None => {
					let _ = credentials::delete_token();
				}
			}

			let snap = result.expect("fetch_board failed");
			println!(
				"snapshot: source={} business_date={} ({}) hotel={} logo={} currency={}",
				snap.source,
				snap.business_date,
				snap.business_date_source,
				snap.hotel.name,
				snap.hotel.logo_data_url.as_ref().map(|s| s.len()).unwrap_or(0),
				snap.hotel.currency
			);
			for r in &snap.rooms {
				println!("  {} | {} | price={:?} | available={} | err={:?}", r.key, r.name, r.price, r.available, r.price_error);
			}
			assert_eq!(snap.source, "live");
			assert!(!snap.rooms.is_empty(), "no room types returned");
			assert!(snap.hotel.logo_data_url.is_some(), "logo should be fetched as data URL");
			assert!(is_valid_date(&snap.business_date));
		});
	}
}
