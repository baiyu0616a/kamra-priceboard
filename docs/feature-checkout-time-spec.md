# 需求草案：配置项「退房钟点时间」（已确认并实施）

日期：2026-12-21　状态：**已确认（仅展示方案 C）并完成实施**

## 0. 最终确认结论（2026-12-21 19:53）

| 确认项 | 你的选择 | 落地含义 |
|---|---|---|
| 用途 | **仅展示退房时间**（方案 C） | **不改变取数**：日期、房价、剩余房量仍按 KamraPMS 营业日（`business_date`）与现有接口；不做“到点切次日” |
| 切日标题（Q2） | 标题自动切换（推荐） | 因选定 C 仅展示、不切日，此项**不启用**：中央标题固定「今日房价」、日期仍按营业日（若后续想启用“到点切次日 + 标题自动切换”，按 §2 实施即可） |
| 默认值 | 固定 `12:00` | 不与 PMS `checkout_time` 自动同步；设置页可改 |
| 页面展示 | **页脚显示** → 20:30 移至标题区日期下方胶囊 → 20:35 加粗放大为醒目徽标 | 标题/日期正下方徽标「退房时间 HH:MM」：鼠尾草浅底（`--color-ok-bg`）+ 1.5px 描边 + 轻阴影，标签 650/14–18px、时间 800/22–28px 价格色，深浅主题自适应；页脚只显示「房价与剩余房量由 KamraPMS 提供」 |

> 若你的本意其实是“到点切次日”（方案 A），告诉我即可按 §2 的规则追加实施（会改变日期/房价/房量取数夜）。

## 1. 配置项定义

| 项目 | 建议方案 |
|---|---|
| 名称 | 退房钟点时间（`checkoutTime`） |
| 类型 | 24 小时制 `HH:MM`（00:00–23:59），精确到分钟 |
| 默认值 | `12:00` |
| 存储 | Tauri Store `settings.json`（非敏感配置）；Rust `Settings` 新增 `checkout_time: String` |
| 校验 | 格式非法（如 `25:00`、`12:60`、空）时回退默认 `12:00`；前端输入框同步校验 |
| 设置页位置 | 「刷新与库存」区（或「外观」区，最终随确认结果） |

## 2. 语义（推荐方案 A：到点切到下一营业夜）

> 这是当前最符合“电子房价牌”场景的理解；如你的本意是 B/C，见 §4。

**取数基准日 `stayDate`（价牌展示的房价/房量适用夜）**：

- 本地当前时间 **<** 退房钟点 → `stayDate = PMS 营业日期 business_date`
- 本地当前时间 **≥** 退房钟点 → `stayDate = business_date + 1 天`

示例（`business_date = 2026-12-18`，退房钟点 `12:00`）：

| 本地时刻 | 展示的房价/房量夜 | 日期行 |
|---|---|---|
| 12-18 11:59 | 12-18 当晚 | 2026年12月18日 星期五 |
| 12-18 12:00 起 | 12-19 当晚 | 2026年12月19日 星期六 |

**取数影响**：

- 报价 `kamra.api.get_quote`：`check_in_date = stayDate`、`check_out_date = stayDate + 1`（仍为 1 晚、2 成人、仅房费、含税总价 `amount_after_tax`）
- 房量 `kamra.api.availability_calendar`：`start_date = stayDate`、`days = 1`，取 `cells[0].available`
- 房型、排序、酒店品牌、Logo、营业日期来源逻辑不变（`booking_options` / `property_profile` / `front_desk_snapshot` 仍按 PMS 营业日期与缓存策略）
- `business_date` 仍取自 PMS（夜审后才前进）；切日只影响“展示的房价夜”，不改写 PMS 数据

**边界与时效**：

- **到点即时生效**：除常规刷新周期外，额外计算“距下一个退房钟点的毫秒差”，到点立刻触发一次刷新（不等 60 秒）；常规刷新/手动刷新/重新连接同样按当前 `stayDate` 取数。
- **夜审协同**：凌晨夜审后 `business_date` 已前进（如 03:00 变为 12-19），此时本地时间 < 12:00 → `stayDate = 12-19`，不会回退或跳两天。
- **PMS 不可达**：保留最近一次成功快照与连接异常提示；营业日期回退本机日期时按同一规则计算 `stayDate`（仍显示“本机日期”标记）；恢复后按当前时刻取对应夜。
- **跨日/跨月/跨年**：`stayDate = business_date + 1` 走日期加法（闰年、月末、年末均覆盖单测）。
- **缓存**：`booking_options` / `property_profile` 缓存键不含 `stayDate`（不随切日失效）；`availability_calendar` 与 `get_quote` 每轮按 `stayDate` 实时取。

## 3. 展示（待确认项见 §5）

- 日期行显示 `stayDate` 的 `YYYY年MM月DD日 星期X`。
- 标题「今日房价」在切到次日后是否变为「明日房价」/保持原标题/加“次日”角标 —— 见确认项 Q2。
- 退房时间本身是否显示在页面上 —— 见确认项 Q4。
- 设置页提示文案：如“到达该时间后，价牌自动切换到下一营业夜的房价与房量（默认 12:00）”。

## 4. 其他候选语义（若与你的本意不符请指出）

- **方案 B：传给 PMS 报价接口的 `check_out_time`**。`get_quote` 支持 `check_in_time` / `check_out_time`（HH:MM），但据 PMS 源码仅对**同日 day-use / 钟点房 / 分时段计划**计价生效；当前价牌是 1 晚过夜报价（`check_out_date = 入住日 + 1`），传 `check_out_time` 对过夜价基本无影响。如你要做钟点房/日用房价格展示，需要另外定义：适用房型、入住钟点、时长/分段规则、展示形式（会是新功能，不只是配置项）。
- **方案 C：仅展示/覆盖提示**。只在界面显示“退房时间 12:00”（PMS `property_profile.checkout_time` 已有该字段，配置用于覆盖显示），不改变取数。实现最轻，但价牌数据不会随退房钟点变化。
- **方案 A+B**：到点切次日 + 报价时附带 `check_out_time`（若后续要做钟点房）。

## 5. 确认项（见对话中的 4 个问题）

1. **用途**：A 到点切次日（推荐）/ A+B / 仅展示；
2. **切日后标题**：自动切换「今日房价」↔「明日房价」（推荐）/ 固定「今日房价」+ 日期变 / 固定「今日房价」+“次日”角标；
3. **默认值来源**：固定 `12:00`（推荐，可改）/ 首次读取 PMS `property_profile.checkout_time`（当前实测 12:00），之后以保存值为准；
4. **页面是否显示退房时间**：不单独显示（推荐，仅参与切日计算）/ 日期行旁小字「退房 12:00」/ 页脚显示。

## 6. 确认后的改动范围

- **Rust**：`Settings.checkout_time`（默认 `12:00`、`sanitized` 校验）+ 单测；`pms.rs` 新增纯函数 `stay_date(business_date, now_local_minutes, checkout_minutes) -> (stayDate, is_next_day)` + 单测；`fetch_board` 用 `stayDate` 取房量与报价；快照新增 `stayDate` 与 `stayDateIsNext` 字段（`businessDate` 保留）。
- **前端**：`AppSettings`/`DEFAULT_SETTINGS` 增加 `checkoutTime`；设置页新增时间输入（校验、保存）；`DisplayView` 用 `stayDate` 展示日期与标题逻辑；到点定时刷新（最近一次刷新调度到退房钟点整）；Mock 预览支持（`?checkout=HH:MM` 等）；`DateFallback` 逻辑沿用。
- **文档**：README（功能/配置表/IPC 字段）、`docs/install-and-config.md`（配置表/数据规则）、`docs/test-checklist.md`（新增验证记录与现场项）、必要时 README 预览图。
- **交付**：`npm run build`、`cargo test`（新增切日单测 + 实网测试断言 `get_quote` 日期）、Mock 截图、真机验证（把退房钟点设成 1–2 分钟后，观察自动从“今日”切到“明日”并截图）、重新构建 NSIS 安装包并升级安装、commit & push（`origin/main`）。

## 7. 验证计划（确认后执行）

- 单测：钟点前 1 分钟 / 钟点整 / 钟点后 1 分钟；跨月（12-31→01-01）、闰年（02-28→02-29）；非法配置回退；PMS 营业日已前进的凌晨场景。
- 实网：临时把退房钟点设为已过时刻 → `fetch_board` 的报价入参 `check_in_date` 为 `business_date + 1`；恢复设置。
- 真机：设置页把退房钟点设为当前时间后 1–2 分钟 → 到点后界面日期、房价、房量自动切换到次日（无需手动刷新），截图核对。
- 回归：原有 16 项单测 + 构建 + 安装包；确保不再触碰已保存的凭据（沿用备份/恢复约定）。

## 8. 实施记录（方案 C：仅展示，2026-12-21 19:57）

**回退点（改动前）**：commit `d5a26dd`；分支 `backup/before-checkout-time`；标签 `backup-2026-12-21-before-checkout-time`；源码+安装包 zip 备份 `.workbuddy/backups/kamra-priceboard-src-2026-12-21-1958.zip`。

**代码改动**（不涉及 `pms.rs` 取数与报价逻辑）：

- Rust `settings.rs`：`Settings` 新增 `checkout_time: String`（默认 `"12:00"`），`normalize_checkout_time()` 校验/规范化（接受 `H:MM`/`HH:MM`，输出 `HH:MM`；小时 00–23、分钟 00–59；非法、缺省回退 `12:00`）；`sanitized()` 调用；新增单测 `checkout_time_default_normalize_and_fallback`（`cargo test` 共 **17 passed**）。
- TS `types/window.ts`：`AppSettings.checkoutTime`、`DEFAULT_SETTINGS.checkoutTime = "12:00"`。
- `SettingsView.vue`：「外观」区新增「退房钟点时间」输入（24 小时制 `HH:MM`，最长 5 位，默认占位 `12:00`）+ 校验提示 + 保存 payload + 回填。
- `DisplayView.vue`：最初页脚改为「房价与剩余房量由 KamraPMS 提供 · 退房时间 {{ checkoutLabel }}」；**20:30 按反馈“页脚不够明显”优化**：退房时间改由 `RateHeader.vue` 在日期正下方渲染为带边框胶囊（`退房时间` 标签 + 加粗鼠尾草色时间 `HH:MM`，卡片底 + 细描边 + 轻阴影，深浅主题自适应），页脚恢复为只显示「房价与剩余房量由 KamraPMS 提供」；`checkoutLabel` 对非法/缺失值回退 `12:00`，仅展示，不参与任何日期/报价/房量计算。
- `useRoomRates.ts`：仅浏览器 Mock 预览支持 `?checkout=HH:MM` 覆盖（非 Tauri 环境）。
- 文档：README、`docs/install-and-config.md`、本规格、测试记录；README 预览图按新页脚重新生成。

**验证**：

- `npm run build`（TS strict + Vite）通过；`cargo test` 17 passed / 1 ignored（实网测试未改动）。
- Mock 截图：默认页脚「退房时间 12:00」；`?checkout=14:30` 页脚显示「退房时间 14:30」；设置页「外观」区显示退房钟点时间字段（值 12:00）。
- 真机（已安装 release + 真实 PMS）：预设 `checkoutTime=13:30` 启动，页脚显示「房价与剩余房量由 KamraPMS 提供 · 退房时间 13:30」；测试结束已恢复原设置；**全程未读写凭据管理器**（凭据条目保持存在）。
- 发布包重新构建（NSIS 13.82 MiB）并静默升级本机安装。
