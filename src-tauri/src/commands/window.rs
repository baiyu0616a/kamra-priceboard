use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::settings::{self, Settings};
use crate::state::{AppState, WindowRuntime};

/// 视觉设计参考尺寸（逻辑像素）；真实窗口尺寸始终按显示器分辨率自适应。
const DESIGN_WIDTH: f64 = 768.0;
const DESIGN_HEIGHT: f64 = 1360.0;

/// 窗口状态变化事件（前端监听以同步右键菜单/设置页）。
const WINDOW_STATE_EVENT: &str = "window-state-changed";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
	pub index: usize,
	pub name: Option<String>,
	pub x: i32,
	pub y: i32,
	pub width: u32,
	pub height: u32,
	pub scale_factor: f64,
	pub is_primary: bool,
	pub is_current: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
	pub fullscreen: bool,
	pub always_on_top: bool,
	/// 持久化偏好：Some(1)=第二显示器，None=主显示器
	pub preferred_monitor: Option<usize>,
	/// 当前实际目标显示器索引
	pub target_index: Option<usize>,
	pub monitor_count: usize,
	/// 窗口此刻实际所在显示器索引
	pub current_monitor_index: Option<usize>,
	pub current_monitor_name: Option<String>,
}

type MonitorKey = (Option<String>, i32, i32, u32, u32);

/// Win32 设备路径 `\\.\DISPLAY3` → 展示用名称 `DISPLAY3`。
fn display_name(m: &Monitor) -> Option<String> {
	m.name()
		.map(|raw| raw.trim_start_matches(r"\\.\").to_string())
		.filter(|s| !s.is_empty())
}

fn monitor_key(m: &Monitor) -> MonitorKey {
	(
		m.name().cloned(),
		m.position().x,
		m.position().y,
		m.size().width,
		m.size().height,
	)
}

struct Snapshot {
	monitors: Vec<Monitor>,
	primary_index: usize,
	current_index: Option<usize>,
}

fn snapshot(app: &AppHandle, window: &WebviewWindow) -> Result<Snapshot, String> {
	let monitors = app.available_monitors().map_err(|e| e.to_string())?;
	let primary = app.primary_monitor().map_err(|e| e.to_string())?;
	let current = window.current_monitor().map_err(|e| e.to_string())?;
	let primary_index = primary
		.as_ref()
		.and_then(|p| monitors.iter().position(|m| monitor_key(m) == monitor_key(p)))
		.unwrap_or(0);
	let current_index = current
		.as_ref()
		.and_then(|c| monitors.iter().position(|m| monitor_key(m) == monitor_key(c)));
	Ok(Snapshot {
		monitors,
		primary_index,
		current_index,
	})
}

/// 解析目标显示器：运行期目标 → 持久化偏好 → 主显示器。
/// 索引越界（显示器被拔除/减少）时逐级回退，绝不假设坐标为正数。
fn resolve_target(rt: &WindowRuntime, count: usize, primary: usize) -> usize {
	if count == 0 {
		return 0;
	}
	if let Some(t) = rt.target_index {
		if t < count {
			return t;
		}
	}
	if let Some(p) = rt.preferred_monitor {
		if p < count {
			return p;
		}
	}
	primary.min(count - 1)
}

/// 非全屏（无边框窗口）模式下的几何信息：按 768×1360 逻辑尺寸在目标显示器内居中，
/// 超出显示器物理尺寸时收缩到显示器大小；全部使用物理像素，正确处理负坐标。
fn windowed_geometry(m: &Monitor) -> (u32, u32, i32, i32) {
	let scale = if m.scale_factor() > 0.0 { m.scale_factor() } else { 1.0 };
	let mw = m.size().width;
	let mh = m.size().height;
	let w = ((DESIGN_WIDTH * scale).round() as u32).clamp(320, mw.max(320));
	let h = ((DESIGN_HEIGHT * scale).round() as u32).clamp(240, mh.max(240));
	let x = m.position().x.saturating_add(((mw as i64 - w as i64) / 2) as i32);
	let y = m.position().y.saturating_add(((mh as i64 - h as i64) / 2) as i32);
	(w, h, x, y)
}

/// 把窗口放到指定显示器上（全屏或无边框窗口模式）。
/// 关键顺序：先退出全屏 → 移动/调整尺寸 → 再进入全屏，确保 Windows 把全屏落在目标显示器上。
fn place_on_monitor(
	window: &WebviewWindow,
	m: &Monitor,
	fullscreen: bool,
	always_on_top: bool,
) -> Result<(), String> {
	window
		.set_always_on_top(always_on_top)
		.map_err(|e| e.to_string())?;
	if window.is_fullscreen().unwrap_or(false) {
		window.set_fullscreen(false).map_err(|e| e.to_string())?;
	}
	if fullscreen {
		window
			.set_position(PhysicalPosition::new(m.position().x, m.position().y))
			.map_err(|e| e.to_string())?;
		window
			.set_size(PhysicalSize::new(m.size().width, m.size().height))
			.map_err(|e| e.to_string())?;
		window.set_fullscreen(true).map_err(|e| e.to_string())?;
	} else {
		let (w, h, x, y) = windowed_geometry(m);
		window
			.set_size(PhysicalSize::new(w, h))
			.map_err(|e| e.to_string())?;
		window
			.set_position(PhysicalPosition::new(x, y))
			.map_err(|e| e.to_string())?;
	}
	Ok(())
}

fn state_from_runtime(app: &AppHandle, window: &WebviewWindow) -> Result<WindowState, String> {
	let snap = snapshot(app, window)?;
	let rt = app
		.state::<AppState>()
		.window
		.lock()
		.map_err(|_| "window state lock poisoned".to_string())?
		.clone();
	let current_monitor_name = snap
		.current_index
		.and_then(|i| snap.monitors.get(i))
		.and_then(display_name);
	Ok(WindowState {
		fullscreen: rt.fullscreen,
		always_on_top: rt.always_on_top,
		preferred_monitor: rt.preferred_monitor,
		target_index: rt.target_index,
		monitor_count: snap.monitors.len(),
		current_monitor_index: snap.current_index,
		current_monitor_name,
	})
}

fn broadcast(app: &AppHandle, st: &WindowState) {
	let _ = app.emit(WINDOW_STATE_EVENT, st);
}

/// 按运行期状态把窗口放到解析出的目标显示器，并广播最新状态。
fn apply_runtime(app: &AppHandle, window: &WebviewWindow) -> Result<WindowState, String> {
	let snap = snapshot(app, window)?;
	if snap.monitors.is_empty() {
		return Err("未检测到任何显示器".into());
	}
	let (target, fullscreen, always_on_top) = {
		let state = app.state::<AppState>();
		let mut rt = state
			.window
			.lock()
			.map_err(|_| "window state lock poisoned".to_string())?;
		if let Some(t) = rt.target_index {
			if t >= snap.monitors.len() {
				rt.target_index = None;
			}
		}
		let target = resolve_target(&rt, snap.monitors.len(), snap.primary_index);
		rt.target_index = Some(target);
		(target, rt.fullscreen, rt.always_on_top)
	};
	place_on_monitor(
		window,
		&snap.monitors[target],
		fullscreen,
		always_on_top,
	)?;
	let st = state_from_runtime(app, window)?;
	broadcast(app, &st);
	Ok(st)
}

// ---------------------------------------------------------------------------
// 启动定位
// ---------------------------------------------------------------------------

/// 启动时调用：读取持久化配置 → 定位到第二显示器（不存在则主屏）→ 全屏无边框置顶 → 显示。
pub fn startup(app: &AppHandle, s: Settings) {
	let Some(window) = app.get_webview_window("main") else {
		log::error!("main window not found at startup");
		return;
	};
	{
		let state = app.state::<AppState>();
		let mut rt = match state.window.lock() {
			Ok(guard) => guard,
			Err(_) => return,
		};
		rt.preferred_monitor = s.preferred_monitor;
		rt.fullscreen = s.fullscreen;
		rt.always_on_top = s.always_on_top;
		rt.target_index = None;
	}
	if let Err(err) = apply_runtime(app, &window) {
		log::error!("startup display placement failed: {err}");
	}
	let _ = window.show();
	let _ = window.set_focus();
}

/// 后台守护：每 2 秒检查显示器拓扑；拓扑变化时重新解析目标（拔除→回退主屏，重插→回到第二屏），
/// 稳态下若窗口被系统移出目标显示器则拉回。
pub fn spawn_monitor_watchdog(app: AppHandle) {
	std::thread::spawn(move || {
		let mut last_sig: Option<Vec<MonitorKey>> = app
			.available_monitors()
			.ok()
			.map(|list| list.iter().map(monitor_key).collect());

		loop {
			std::thread::sleep(Duration::from_millis(2000));
			let Some(window) = app.get_webview_window("main") else {
				break;
			};
			let Ok(monitors) = app.available_monitors() else {
				continue;
			};
			let sig: Vec<MonitorKey> = monitors.iter().map(monitor_key).collect();
			if monitors.is_empty() {
				continue;
			}

			if last_sig.as_ref() != Some(&sig) {
				last_sig = Some(sig);
				if let Ok(mut rt) = app.state::<AppState>().window.lock() {
					rt.target_index = None;
				}
				if let Err(err) = apply_runtime(&app, &window) {
					log::warn!("re-apply display after monitor change failed: {err}");
				}
				continue;
			}

			let target = {
				let state = app.state::<AppState>();
				let Ok(rt) = state.window.lock() else { continue };
				rt.target_index
			};
			let Some(target) = target else { continue };
			let Some(target_monitor) = monitors.get(target) else {
				continue;
			};
			if let Ok(Some(current)) = window.current_monitor() {
				if monitor_key(&current) != monitor_key(target_monitor) {
					if let Err(err) = apply_runtime(&app, &window) {
						log::warn!("re-assert target monitor failed: {err}");
					}
				}
			}
		}
	});
}

// ---------------------------------------------------------------------------
// IPC 命令
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_monitors(window: WebviewWindow) -> Result<Vec<MonitorInfo>, String> {
	let app = window.app_handle();
	let snap = snapshot(app, &window)?;
	Ok(snap
		.monitors
		.iter()
		.enumerate()
		.map(|(index, m)| MonitorInfo {
			index,
			name: display_name(m),
			x: m.position().x,
			y: m.position().y,
			width: m.size().width,
			height: m.size().height,
			scale_factor: m.scale_factor(),
			is_primary: index == snap.primary_index,
			is_current: Some(index) == snap.current_index,
		})
		.collect())
}

#[tauri::command]
pub fn get_window_state(app: AppHandle, window: WebviewWindow) -> Result<WindowState, String> {
	state_from_runtime(&app, &window)
}

#[tauri::command]
pub fn set_fullscreen(
	app: AppHandle,
	window: WebviewWindow,
	on: bool,
) -> Result<WindowState, String> {
	let snap = snapshot(&app, &window)?;
	if snap.monitors.is_empty() {
		return Err("未检测到任何显示器".into());
	}
	let (target, always_on_top) = {
		let state = app.state::<AppState>();
		let mut rt = state
			.window
			.lock()
			.map_err(|_| "window state lock poisoned".to_string())?;
		rt.fullscreen = on;
		let target = snap
			.current_index
			.unwrap_or_else(|| resolve_target(&rt, snap.monitors.len(), snap.primary_index))
			.min(snap.monitors.len() - 1);
		rt.target_index = Some(target);
		(target, rt.always_on_top)
	};
	place_on_monitor(&window, &snap.monitors[target], on, always_on_top)?;
	let st = state_from_runtime(&app, &window)?;
	broadcast(&app, &st);
	Ok(st)
}

#[tauri::command]
pub fn set_always_on_top(
	app: AppHandle,
	window: WebviewWindow,
	on: bool,
) -> Result<WindowState, String> {
	window
		.set_always_on_top(on)
		.map_err(|e| e.to_string())?;
	{
		let state = app.state::<AppState>();
		let mut rt = state
			.window
			.lock()
			.map_err(|_| "window state lock poisoned".to_string())?;
		rt.always_on_top = on;
	}
	let st = state_from_runtime(&app, &window)?;
	broadcast(&app, &st);
	Ok(st)
}

fn move_to(app: &AppHandle, window: &WebviewWindow, index: usize) -> Result<WindowState, String> {
	let snap = snapshot(app, window)?;
	if snap.monitors.is_empty() || index >= snap.monitors.len() {
		return Err(format!(
			"显示器索引 {index} 超出范围（当前共 {} 台）",
			snap.monitors.len()
		));
	}
	let (fullscreen, always_on_top) = {
		let state = app.state::<AppState>();
		let mut rt = state
			.window
			.lock()
			.map_err(|_| "window state lock poisoned".to_string())?;
		rt.target_index = Some(index);
		(rt.fullscreen, rt.always_on_top)
	};
	place_on_monitor(
		window,
		&snap.monitors[index],
		fullscreen,
		always_on_top,
	)?;
	let st = state_from_runtime(app, window)?;
	broadcast(app, &st);
	Ok(st)
}

#[tauri::command]
pub fn move_to_monitor(
	app: AppHandle,
	window: WebviewWindow,
	index: usize,
) -> Result<WindowState, String> {
	move_to(&app, &window, index)
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Settings {
	settings::load_settings(&app)
}

/// 保存设置（非敏感配置），并立即按新的窗口偏好重新定位。
#[tauri::command]
pub fn save_settings(
	app: AppHandle,
	window: WebviewWindow,
	settings: Settings,
) -> Result<Settings, String> {
	let clean = settings.sanitized();
	settings::persist_settings(&app, &clean)?;
	{
		let state = app.state::<AppState>();
		let mut rt = state
			.window
			.lock()
			.map_err(|_| "window state lock poisoned".to_string())?;
		rt.preferred_monitor = clean.preferred_monitor;
		rt.fullscreen = clean.fullscreen;
		rt.always_on_top = clean.always_on_top;
		// 偏好变化后重新解析目标显示器
		rt.target_index = None;
	}
	if let Err(err) = apply_runtime(&app, &window) {
		log::warn!("apply display after settings save failed: {err}");
	}
	Ok(clean)
}

/// 正常退出应用（结束进程与后台刷新任务，不是隐藏窗口）。
#[tauri::command]
pub fn quit_app(app: AppHandle) {
	app.exit(0);
}
