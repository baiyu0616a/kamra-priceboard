pub mod pms;
pub mod window;

use crate::settings;
use crate::sun;

/// 计算所在地今日的日出/日落（本地时间 HH:MM），用于深色模式「自动」主题。
/// 坐标缺省时使用设置默认值（示例位置）。
#[tauri::command]
pub fn get_sun_times(latitude: Option<f64>, longitude: Option<f64>) -> sun::SunTimes {
	let lat = latitude.unwrap_or(settings::DEFAULT_LATITUDE);
	let lon = longitude.unwrap_or(settings::DEFAULT_LONGITUDE);
	sun::sun_times_today(lat.clamp(-90.0, 90.0), lon.clamp(-180.0, 180.0))
}
