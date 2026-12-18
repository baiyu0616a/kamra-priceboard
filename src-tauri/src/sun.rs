//! 日出 / 日落计算（NOAA 简化太阳位置算法，纯本地计算，不依赖网络）。
//!
//! 输入：日期、纬度、经度、本地时区偏移（分钟）；输出：本地时间 `HH:MM` 的日出/日落，
//! 以及极昼/极夜标记。用于深色模式的「自动」主题：白天浅色、夜晚深色。

use chrono::{Datelike, Local, NaiveDate};
use serde::Serialize;

const ZENITH_DEG: f64 = 90.833; // 官方日出/日落天顶角（含大气折射与太阳视半径）

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SunTimes {
	/// 计算所用本地日期 `YYYY-MM-DD`
	pub date: String,
	/// 日出本地时间 `HH:MM`；极昼/极夜时为 None
	pub sunrise: Option<String>,
	/// 日落本地时间 `HH:MM`；极昼/极夜时为 None
	pub sunset: Option<String>,
	/// "none" = 正常有日出日落；"day" = 极昼（太阳不落）；"night" = 极夜（太阳不升）
	pub polar: String,
}

/// 本地此刻的日出/日落（按本机时区与当天日期）。
pub fn sun_times_today(latitude: f64, longitude: f64) -> SunTimes {
	let now = Local::now();
	let offset_minutes = now.offset().local_minus_utc() / 60;
	sun_times(now.date_naive(), latitude, longitude, offset_minutes)
}

/// 指定日期的日出/日落。`tz_offset_minutes` 为本地时间相对 UTC 的偏移（东八区 = 480）。
pub fn sun_times(date: NaiveDate, latitude: f64, longitude: f64, tz_offset_minutes: i32) -> SunTimes {
	let lat = latitude.clamp(-90.0, 90.0);
	let lon = longitude.clamp(-180.0, 180.0);
	let tz_hours = tz_offset_minutes as f64 / 60.0;
	let result = compute(date, lat, lon, tz_hours);
	SunTimes {
		date: date.format("%Y-%m-%d").to_string(),
		sunrise: result.sunrise.map(format_hhmm),
		sunset: result.sunset.map(format_hhmm),
		polar: result.polar.to_string(),
	}
}

struct Raw {
	sunrise: Option<f64>,
	sunset: Option<f64>,
	polar: &'static str,
}

fn compute(date: NaiveDate, lat: f64, lon: f64, tz_hours: f64) -> Raw {
	let n = date.ordinal() as f64; // 1 月 1 日 = 1
	let lng_hour = lon / 15.0;
	let lat_rad = lat.to_radians();

	// 太阳赤纬（取当地正午近似）
	let t_noon = n + (12.0 - lng_hour) / 24.0;
	let (sin_dec, cos_dec) = solar_declination(t_noon);

	let cos_h = (ZENITH_DEG.to_radians().cos() - sin_dec * lat_rad.sin()) / (cos_dec * lat_rad.cos());
	if cos_h > 1.0 {
		// 太阳整日在地平线以下：极夜
		return Raw { sunrise: None, sunset: None, polar: "night" };
	}
	if cos_h < -1.0 {
		// 太阳整日不落：极昼
		return Raw { sunrise: None, sunset: None, polar: "day" };
	}
	let h0 = cos_h.acos().to_degrees(); // 时角（度）

	Raw {
		sunrise: Some(event_local_minutes(n, lat, lon, tz_hours, 360.0 - h0)),
		sunset: Some(event_local_minutes(n, lat, lon, tz_hours, h0)),
		polar: "none",
	}
}

/// 太阳赤纬的正弦/余弦（NOAA 简化式）。
fn solar_declination(t: f64) -> (f64, f64) {
	let m = 0.9856 * t - 3.289; // 太阳平近点角
	let mut l = m + 1.916 * m.to_radians().sin() + 0.020 * (2.0 * m).to_radians().sin() + 282.634;
	l = l.rem_euclid(360.0); // 太阳真黄经
	let mut ra = (0.91764 * l.to_radians().tan()).atan().to_degrees();
	ra = ra.rem_euclid(360.0);
	// 把赤经校正到与黄经同一象限，再换算为小时
	let l_quad = (l / 90.0).floor() * 90.0;
	let ra_quad = (ra / 90.0).floor() * 90.0;
	ra = (ra + (l_quad - ra_quad)) / 15.0;
	let sin_dec = 0.39782 * l.to_radians().sin();
	let cos_dec = sin_dec.asin().cos();
	// 返回赤纬正余弦；ra 的信息在 event 中由调用方重算（保持函数简单）
	let _ = ra;
	(sin_dec, cos_dec)
}

/// 计算某一事件（日出 h = 360 - H，日落 h = H）的本地时间（分钟，0..1440）。
fn event_local_minutes(n: f64, _lat: f64, lon: f64, tz_hours: f64, h_deg: f64) -> f64 {
	let lng_hour = lon / 15.0;
	let t = n + ((if h_deg > 180.0 { 6.0 } else { 18.0 } - lng_hour) / 24.0);
	let m = 0.9856 * t - 3.289;
	let mut l = m + 1.916 * m.to_radians().sin() + 0.020 * (2.0 * m).to_radians().sin() + 282.634;
	l = l.rem_euclid(360.0);
	let mut ra = (0.91764 * l.to_radians().tan()).atan().to_degrees();
	ra = ra.rem_euclid(360.0);
	let l_quad = (l / 90.0).floor() * 90.0;
	let ra_quad = (ra / 90.0).floor() * 90.0;
	ra = (ra + (l_quad - ra_quad)) / 15.0;

	let t_local = h_deg / 15.0 + ra - 0.06571 * t - 6.622;
	let ut = (t_local - lng_hour).rem_euclid(24.0);
	let local = (ut + tz_hours).rem_euclid(24.0);
	local * 60.0
}

fn format_hhmm(minutes: f64) -> String {
	let total = minutes.round() as i64;
	let m = total.rem_euclid(1440);
	format!("{:02}:{:02}", m / 60, m % 60)
}

#[cfg(test)]
fn parse_hhmm(s: &str) -> i32 {
	let mut it = s.split(':');
	let h: i32 = it.next().unwrap_or("0").parse().unwrap_or(0);
	let m: i32 = it.next().unwrap_or("0").parse().unwrap_or(0);
	h * 60 + m
}

#[cfg(test)]
mod tests {
	use super::*;

	fn date(y: i32, m: u32, d: u32) -> NaiveDate {
		NaiveDate::from_ymd_opt(y, m, d).unwrap()
	}

	#[test]
	fn default_location_winter_sunrise_sunset_reasonable() {
		// 示例位置（23.68N, 113.06E, UTC+8）2026-12-18：日出约 07:00，日落约 17:45
		let r = sun_times(date(2026, 12, 18), 23.6848, 113.0562, 480);
		assert_eq!(r.polar, "none");
		let rise = parse_hhmm(r.sunrise.as_deref().unwrap());
		let set = parse_hhmm(r.sunset.as_deref().unwrap());
		assert!((6 * 60 + 45..=7 * 60 + 20).contains(&rise), "sunrise {rise}");
		assert!((17 * 60 + 30..=18 * 60 + 0).contains(&set), "sunset {set}");
		assert!(set - rise > 10 * 60 && set - rise < 11 * 60 + 30);
	}

	#[test]
	fn default_location_summer_days_are_longer() {
		let winter = sun_times(date(2026, 12, 18), 23.6848, 113.0562, 480);
		let summer = sun_times(date(2026, 6, 21), 23.6848, 113.0562, 480);
		let wl = parse_hhmm(winter.sunset.as_deref().unwrap()) - parse_hhmm(winter.sunrise.as_deref().unwrap());
		let sl = parse_hhmm(summer.sunset.as_deref().unwrap()) - parse_hhmm(summer.sunrise.as_deref().unwrap());
		assert!(sl > wl + 90, "summer {sl} vs winter {wl}");
		assert!((5 * 60 + 30..=6 * 60 + 0).contains(&parse_hhmm(summer.sunrise.as_deref().unwrap())));
	}

	#[test]
	fn london_summer_sunrise_sunset() {
		// 伦敦（51.51N, -0.13E, UTC+1）2026-06-21：日出约 04:43，日落约 21:21
		let r = sun_times(date(2026, 6, 21), 51.5074, -0.1278, 60);
		let rise = parse_hhmm(r.sunrise.as_deref().unwrap());
		let set = parse_hhmm(r.sunset.as_deref().unwrap());
		assert!((4 * 60 + 20..=5 * 60 + 5).contains(&rise), "sunrise {rise}");
		assert!((21 * 60 + 0..=21 * 60 + 45).contains(&set), "sunset {set}");
	}

	#[test]
	fn polar_night_and_polar_day() {
		// 斯瓦尔巴（78.22N, 15.65E, UTC+1）：12 月极夜、6 月极昼
		let winter = sun_times(date(2026, 12, 18), 78.2232, 15.6267, 60);
		assert_eq!(winter.polar, "night");
		assert!(winter.sunrise.is_none() && winter.sunset.is_none());
		let summer = sun_times(date(2026, 6, 21), 78.2232, 15.6267, 60);
		assert_eq!(summer.polar, "day");
		assert!(summer.sunrise.is_none() && summer.sunset.is_none());
	}

	#[test]
	fn southern_hemisphere_seasons_are_flipped() {
		// 悉尼（-33.87, 151.21, UTC+10）12 月：昼长夜短（约 14.5 小时）
		let r = sun_times(date(2026, 12, 18), -33.8688, 151.2093, 600);
		let rise = parse_hhmm(r.sunrise.as_deref().unwrap());
		let set = parse_hhmm(r.sunset.as_deref().unwrap());
		assert!(set - rise > 14 * 60, "sydney summer day length {} min", set - rise);
	}

	#[test]
	fn format_and_parse_roundtrip() {
		assert_eq!(format_hhmm(0.0), "00:00");
		assert_eq!(format_hhmm(6.0 * 60.0 + 58.6), "06:59");
		assert_eq!(format_hhmm(24.0 * 60.0 - 1.0), "23:59");
		assert_eq!(parse_hhmm("06:59"), 419);
	}
}
