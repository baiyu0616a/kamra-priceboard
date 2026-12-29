# Kamra 电子房价牌（KamraPMS Price Board）

连接本地 KamraPMS 的酒店电子房价牌 Windows 桌面客户端：Windows 开机自动启动 → 自动定位第二显示器 → 全屏无边框置顶 → 读取酒店品牌、房型、当日房价与剩余可售房量 → 每 60 秒自动刷新。日常无需键盘鼠标，管理时通过自定义右键菜单完成。

技术栈：Tauri 2 · Rust（reqwest / keyring）· Vue 3 · TypeScript（strict）· Vite · 原生 CSS · Tauri Store · Tauri Autostart · Tauri Single Instance。

> 文档索引：安装与配置 [`docs/install-and-config.md`](docs/install-and-config.md) · 接口映射与实测 [`docs/phase1-api-mapping.md`](docs/phase1-api-mapping.md) · 测试记录与现场复核 [`docs/test-checklist.md`](docs/test-checklist.md)

## 界面预览

![界面预览：浅色（默认字体）与深色（可画榜书 CN）](docs/preview.png)

> 左：浅色主题 · 默认系统字体；右：深色主题 · 内置「可画榜书 CN」标题字体。图中数据为脱敏 Mock 示例（右上角已标注「MOCK 数据 · 非实时」）。

## 环境要求（开发）

| 组件 | 版本 | 说明 |
|---|---|---|
| Node.js | ≥ 22.12 | 前端构建（本机 22.23） |
| Rust | stable `x86_64-pc-windows-msvc` | `rustup` 安装；`%USERPROFILE%\.cargo\bin` 需在 PATH（本机 1.100.1） |
| MSVC Build Tools | VS 2022 + C++ 生成工具 | 链接 Tauri 后端（本机 14.44） |
| WebView2 Runtime | Win10/11 自带 | 界面运行时 |

## 常用命令

```bash
npm install                 # 安装前端依赖
npm run dev                 # 仅前端（浏览器预览，自动走 Mock 并显示 MOCK 标记）
npm run tauri dev           # 开发运行（真实 Tauri + 真实 PMS）
npm run build               # vue-tsc 严格类型检查 + vite 构建 → dist/
npm run tauri build         # 发布构建 + NSIS 安装包 → src-tauri/target/release/bundle/nsis/

cd src-tauri && cargo test  # Rust 单元测试
cd src-tauri && KAMRA_TEST_KEY=... KAMRA_TEST_SECRET=... cargo test live_fetch_board -- --ignored --nocapture   # 实网集成测试
```

## 功能清单

- **电子价牌展示**：酒店 LOGO + 名称（PMS 动态读取，无 LOGO 用默认占位图形）、`ROOM RATES · TODAY / 今日房价 / YYYY年MM月DD日 星期X`、**日期正下方醒目标徽「退房时间 HH:MM」**（鼠尾草浅底 + 描边、时间大号加粗、深浅主题自适应）、房型卡片（左名称 / 右库存状态 + 今日价格，价格固定右对齐）、底部「房价与剩余房量由 KamraPMS 提供」。退房钟点时间可在设置页配置（`checkoutTime` 默认 `12:00`，仅展示、不改变取数日期）。
- **库存状态**：`0` 已售罄（中性灰，仍显示名称与价格）／`1..N` 紧张（低饱和暖橙）／`>N` 充足（鼠尾草绿）；数量与状态同时显示；阈值可配置；售罄不隐藏。
- **动态布局**：房型数 1～14+ 自适应——卡片等分高度并设上限、字号随卡片高度缩放（容器查询单位）；**单页最多显示的房型数可在设置页配置（`maxRoomsPerPage`，默认 6，范围 1–20）**，房型数量超过该值自动翻页（按顺序装满，如 7 个房型 → 6 + 1；每 7 秒一页，底部圆点指示）；屏幕高度放不下时按最小可读高度（88px）进一步减少每页数量，保证不截断、无滚动条、无白边。
- **数据同步**：首次立即拉取；默认 60 秒刷新（10–3600 可配）；**每轮刷新都会向 PMS 重新获取最新启用房型列表**（`booking_options`），在 PMS 中禁用/新增房型最迟下一轮刷新同步到价牌；失败保留最近成功数据并显示「连接异常 · 缓存时间」；显示最后更新时间；同一时刻仅一轮刷新；卸载/退出时停止定时器。
- **窗口管理**：默认第二显示器（越界/拔除逐级回退主显示器，支持负坐标）；全屏无边框置顶；退出全屏仍无边框（768×1360 逻辑尺寸居中、超界收缩）；置顶/全屏/关闭三者独立；显示器拓扑守护（2 秒轮询，拔除回退、重插回位）；单实例；**不进入 Alt+Tab 切换器与任务栏**（`skipTaskbar: true`，在另一块屏上 Alt+Tab 不会误选价牌，管理仍通过价牌屏右键菜单或再次双击快捷方式唤起）。
- **右键菜单**（全屏下可用，纯 DOM 覆盖层）：立即刷新数据 / 重新连接 PMS / 取消·恢复窗口置顶 / 退出·恢复全屏 / 切换显示器（显示器列表）/ 开机自启动（开关状态）/ 设置 / 关闭程序（二次确认）。
- **设置页**：PMS 地址、物业名、连接测试（网络→凭据→物业三步结果）、API Key/Secret（只写 Windows 凭据管理器，不回显）、刷新间隔、库存阈值、外观（主题模式 / 标题字体 / 单页最大房型数 / 退房钟点时间 / 所在地坐标）、默认展示显示器、置顶、全屏、开机自启动、保存设置、返回展示页面。
- **外观**：
  - 深色模式：`自动`（按所在地当日日出/日落，白天浅色、夜晚深色，极昼恒浅色、极夜恒深色；坐标默认示例位置，可在设置页修改，纯本地计算不联网，每 30 秒重估）/ `浅色` / `深色`（手动模式直接覆盖自动选择，并持久化）；右键菜单「外观主题」可快速切换。
  - 标题字体：可配置（`titleFont`）：`default` 保持现有系统无衬线字体（默认）；`kebao` 使用内置「可画榜书 CN」（来源 `可画榜书CN字体包.zip` → `kebao-bangshu-cn.woff2`，作用于酒店名称与「今日房价」标题，缺字自动回退系统字体）。
  - 字号：LOGO 尺寸 `clamp(60px,8.4vmin,84px)`（初版 40–52px）；品牌区酒店名称 `clamp(28px,4.6vmin,42px)`（初版 16–20px）；「今日房价」主标题 `clamp(40px,6.4vmin,60px)`（初版 26–40px）；眉标与日期同步略增。
- **图标**：应用 exe、NSIS 安装包、开始菜单/桌面快捷方式的图标统一取自 PMS 的 `http://pms.example.local:8080/assets/kamra/frontend/kamra-mark.svg`（蓝本存于 `src-tauri/icons/kamra-mark.svg`，栅格主图 `app-icon.png` 1024×1024，`src-tauri/icons/icon.ico` 为 16–256 标准多尺寸 ICO：≤128 为 32 位 BMP 条目、256 为 PNG 条目）。
- **安全**：所有 PMS 请求经 Rust `reqwest`；凭据只存 Windows 凭据管理器（`keyring`，目标名 `kamra-priceboard`）；日志与错误不含凭据；401/403/417/5xx/网络/超时统一分类；超时 5s 连接 / 15s 请求；Tauri capabilities 最小权限集。

## 目录结构

```
src/
  assets/fonts/        kebao-bangshu-cn.woff2（内置「可画榜书 CN」标题字体）
  components/          BrandHeader · RateHeader · RoomTypeCard · ConnectionStatus · ContextMenu · ConfirmDialog
  composables/         useRoomRates.ts（定时/防并发/失败保留）· useWindowManager.ts · useTheme.ts（深色模式/日出日落）
  mocks/               board.mock.ts（明确标记 Mock，仅浏览器预览）
  services/            pms.ts · window.ts（invoke 封装）· autostart.ts · appearance.ts（get_sun_times）
  types/               pms.ts · window.ts
  utils/format.ts      价格/日期/状态文案格式化
  styles/              fonts.css（@font-face）· variables.css（明暗主题令牌 + 标题字体切换）· global.css
  views/               DisplayView.vue（价牌）· SettingsView.vue（设置）
  App.vue / main.ts
src-tauri/src/
  commands/window.rs   多显示器 / 全屏 / 置顶 / 设置 / 退出（+ 显示器守护线程）
  commands/pms.rs      pms_fetch_board / 凭据 / 连接测试
  commands/mod.rs      get_sun_times（日出/日落）
  pms.rs               reqwest 客户端、缓存、错误分类、Logo 重写+内嵌、实网测试
  sun.rs               日出/日落本地计算（NOAA 算法，含极昼极夜；单元测试）
  credentials.rs       Windows 凭据管理器读写
  settings.rs          Tauri Store（settings.json → key "settings"）+ 配置校验
  state.rs             窗口运行期状态（Mutex）
  lib.rs / main.rs     插件注册、启动定位、IPC 注册
docs/
  phase1-api-mapping.md   接口映射表与 2.8.9 实测校验
  install-and-config.md   安装、配置、使用、故障排查
  test-checklist.md       测试记录 + 现场复核清单
```

## 数据流与接口（KamraPMS 2.8.9 实测）

```
Vue (useRoomRates, 60s 定时)
   │  invoke pms_fetch_board(force)
   ▼
Rust PmsService（并发保护 + 缓存/失败回退 + 统一错误分类）
   ├─ kamra.public_api.default_property   （property 留空时解析物业）
   ├─ kamra.apps.property_profile         （酒店名 / LOGO / 币种；10 分钟缓存）
   ├─ kamra.api.front_desk_snapshot       （business_date；5 分钟缓存，降频）
   ├─ kamra.api.booking_options           （房型与顺序；**每轮刷新重新获取**，仅请求失败时回退上次列表）
   ├─ kamra.api.availability_calendar     （当日真实可售房量 cells[0].available）
   └─ kamra.api.get_quote ×N              （1 晚 / 2 成人 / 仅房费，取含税总价 amount_after_tax）
```

鉴权：`Authorization: token <api_key>:<api_secret>`（设置页只需填 API Key 与 API Secret 两项，不需要账号/用户名/密码）。接口全部命中 scope `frontdesk.read`（详见 `docs/phase1-api-mapping.md`）。

## 非敏感配置（`%APPDATA%\com.kamra.priceboard\settings.json`，key `settings`）

| 字段 | 默认 | 说明 |
|---|---|---|
| `pmsUrl` | `http://pms.example.local:8080` | PMS 服务地址（origin） |
| `property` | `""` | 物业名，空串 = 自动经 `default_property` 获取 |
| `refreshIntervalSecs` | `60` | 自动刷新间隔（10–3600） |
| `tightThreshold` | `2` | 1..=N 为「紧张」，0 售罄，其余「充足」 |
| `preferredMonitor` | `1` | 默认第二显示器；`null` = 主显示器；越界回退主屏 |
| `alwaysOnTop` | `true` | 窗口置顶 |
| `fullscreen` | `true` | 全屏展示 |
| `themeMode` | `"auto"` | 主题：`auto` 按日出/日落自动；`light` / `dark` 手动覆盖自动 |
| `titleFont` | `"default"` | 标题字体：`default` 系统字体；`kebao` 内置可画榜书 CN |
| `latitude` / `longitude` | `23.6848` / `113.0562` | 所在地坐标（自动主题计算日出/日落；默认示例位置） |
| `maxRoomsPerPage` | `6` | 单页最多显示的房型数（1–20）；超出自动翻页，屏幕放不下时按最小可读高度进一步减少 |
| `checkoutTime` | `"12:00"` | 退房钟点时间（24 小时制 `HH:MM`，00:00–23:59）；在价牌日期下方以鼠尾草浅底描边徽标「退房时间 HH:MM」醒目展示，不改变房价/房量取数日期；非法值回退 `12:00` |

API Key / Secret 不入此文件，只进 Windows 凭据管理器。

## IPC 命令（Rust）

| 命令 | 作用 |
|---|---|
| `get_monitors` | 枚举显示器（索引、名称、坐标、物理尺寸、缩放、主屏/当前） |
| `get_window_state` | 当前全屏/置顶/偏好/目标显示器/所在显示器/显示器数量 |
| `set_fullscreen { on }` | 切换全屏（保持无边框；不改置顶） |
| `set_always_on_top { on }` | 切换置顶（不改全屏） |
| `move_to_monitor { index }` | 移到指定显示器（全屏保持全屏） |
| `get_settings` / `save_settings { settings }` | 读取 / 保存配置并即时应用窗口偏好 |
| `get_sun_times { latitude, longitude }` | 计算所在地今日日出/日落（本地时间 HH:MM，含极昼/极夜标记） |
| `quit_app` | 正常退出进程 |
| `pms_fetch_board { force }` | 拉取价牌快照（`force=true` 清缓存重连） |
| `pms_credential_status` / `pms_save_credentials` / `pms_clear_credentials` | 凭据状态、保存、清除（只进 Windows 凭据管理器） |
| `pms_test_connection` | 连接测试（网络 → 凭据 → 物业） |

事件 `window-state-changed` 在窗口状态变更后广播给前端。

## 阶段进度

| 阶段 | 内容 | 状态 |
|---|---|---|
| 1 | 检查 KamraPMS API，提交接口映射表与认证方案 | ✅ 完成（2.8.9 实测） |
| 2 | 搭建 Tauri 2 + Vue 3 + TS 脚手架，基础窗口与多显示器管理 | ✅ 完成 |
| 3 | 电子价牌 UI（暖白/深灰/鼠尾草绿，Mock 标记验证） | ✅ 完成 |
| 4 | 开机自启动、右键菜单、设置页、关闭确认 | ✅ 完成 |
| 5 | 接入真实 API（Rust reqwest + Credential Manager） | ✅ 完成（实网验证） |
| 6 | 自动刷新、异常处理、库存状态、价格展示 | ✅ 完成 |
| 7 | 综合测试 | ✅ 自动化/真机交互已通过；现场物理项见 `docs/test-checklist.md` 清单 |
| 8 | 打包 NSIS 安装包与安装/配置说明 | ✅ 完成 |

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。

© 2026 白羽

> 说明：代码与文档以 MIT 协议开放；内置字体「可画榜书 CN」及 Kamra 名称/标志的相关权利归各自权利人所有，不在 MIT 授权范围内，商用前请确认字体授权。
