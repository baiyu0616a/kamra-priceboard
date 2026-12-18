// 发布构建时不弹出控制台窗口；调试构建保留控制台以便看日志。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    kamra_priceboard_lib::run()
}
