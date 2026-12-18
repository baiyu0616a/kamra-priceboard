use std::sync::Mutex;

/// 窗口运行期状态（全部由 Rust 侧持有并在变更后广播给前端）。
///
/// - `preferred_monitor`: 用户偏好（持久化在 Tauri Store）：`Some(1)` 表示第二显示器，`None` 表示主显示器。
/// - `target_index`: 当前实际目标显示器索引；显示器拓扑变化时会清空并按偏好重新解析。
#[derive(Debug, Clone)]
pub struct WindowRuntime {
	pub preferred_monitor: Option<usize>,
	pub target_index: Option<usize>,
	pub fullscreen: bool,
	pub always_on_top: bool,
}

impl Default for WindowRuntime {
	fn default() -> Self {
		Self {
			preferred_monitor: Some(1),
			target_index: None,
			fullscreen: true,
			always_on_top: true,
		}
	}
}

pub struct AppState {
	pub window: Mutex<WindowRuntime>,
}

impl Default for AppState {
	fn default() -> Self {
		Self {
			window: Mutex::new(WindowRuntime::default()),
		}
	}
}
