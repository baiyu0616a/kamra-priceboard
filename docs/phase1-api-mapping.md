# 第一阶段：KamraPMS 接口映射表与认证方案（2.8.9 实测校验版）

日期：2026-12-18
状态：**接口已实测通过，待老板确认 §6 的 5 项口径后进入第二阶段**

---

## 0. 结论先行

1. KamraPMS 是 Frappe v16 应用，业务接口全部为 `POST /api/method/<dotted.method>`，无 OpenAPI/Swagger（`/swagger`、`/openapi.json`、`/api-docs` 实测 404）。响应统一包在 `{"message": ...}` 中。
2. 目标服务 `http://pms.example.local:8080/` 实测版本 **2.8.9**（本机 `<本地 kamra-pms 源码目录>` checkout 为 2.7.9，落后 1 个 minor；以下标注【实测 2.8.9】的字段以服务端真实返回为准）。
3. 公开（免鉴权）接口**不可用**：`public_api.showcase` / `search_stay` 返回 417 `Online booking is not enabled for this property.`，必须鉴权。
4. 认证：`Authorization: token <api_key>:<api_secret>`（Frappe Token）**实测通过**；无需 Bearer / OAuth，也不需要账号/用户名/密码——客户端只使用 API Key + API Secret 两项。当前联调用的 API 凭据为全角色权限（非最小权限），见 §5 安全建议。
5. 接口选型已用真实数据定案（§4）：**价格用 `api.get_quote`，剩余房量用 `api.availability_calendar`，酒店信息用 `apps.property_profile`，房型用 `api.booking_options`，营业日期用 `api.front_desk_snapshot.business_date`**。这五个接口全部被服务账号 scope `frontdesk.read` 覆盖 → **方案 A 成立**。

---

## 1. 实测记录（凭据鉴权，2026-12-18）

| 接口 | HTTP | 实测结果 |
|---|---|---|
| `kamra.api.whoami`（带 Token） | 200 | `user: "<API 凭据关联用户>"`，含全部角色（Front Desk / Revenue Manager / Kamra Agent / Kamra Service Account …） |
| `kamra.api.my_properties` | 200 | `[{"name":"示例酒店","property_name":"示例酒店","city":"示例市"}]` |
| `kamra.apps.property_profile` | 200 | 见 §2.2 完整样例 |
| `kamra.reports.business_date` | 200 | `{"property":"示例酒店","business_date":"2026-12-18","calendar_date":"2026-12-18"}` |
| `kamra.api.booking_options` | 200 | 7 个房型（`base_price asc`），`meal_plans` 仅 `EP / Room Only / 0`，`rate_plans: []` |
| `kamra.api.get_quote` ×7 | 200 | 7 个房型全部成功返回价格 |
| `kamra.api.availability_calendar` | 200 | 返回 `start, days, dates, room_types[].cells[]` |
| `kamra.api.available_rooms` ×7 | 200 | 返回可售房间数组；与日历口径存在 1 处差异（§4） |
| `kamra.api.inventory_availability` | 200 | 30 条 SIU 行，`sellable/sellable_per_night/blocked` |
| `kamra.api.front_desk_snapshot` | 200 | `business_date: "2026-12-18"`；arrivals 1 / departures 1 / in_house 2 / rooms 30 |
| `kamra.rates.rate_calendar` | 200 | `tax_inclusive: true`，`rate` 与 `get_quote` 一致 |
| `GET /files/logo.png`（按返回的 `logo_url` 主机 `logo-host.example.internal:8080`） | **000 不可达** | 主机名/地址不对 |
| 同路径改用 `pms.example.local:8080`（不带 Token） | **200** `image/png`（约 26 KB） | Logo 可公开取，需重写主机 |

---

## 2. 字段级映射表（均已 2.8.9 实测）

### 2.1 接口清单

| 展示数据 | 接口 | 鉴权/角色（源码） | `frontdesk.read` 服务账号 | 实测 |
|---|---|---|---|---|
| 连通性测试 | `frappe.ping` | 免登录 | 是 | 200 `pong` |
| 凭据/角色回显 | `kamra.api.whoami` | 免登录 | 是 | 200 |
| 物业名（入参引导） | `kamra.public_api.default_property` | 免登录 | 是 | 200 `"示例酒店"` |
| 酒店名/LOGO/币种/时区 | `kamra.apps.property_profile` | 登录 + READ_ROLES | **是**（`rest`） | 200 |
| 房型清单 + PMS 排序 | `kamra.api.booking_options` | Front Desk / Kamra Agent | **是** | 200 |
| 当日价格 | `kamra.api.get_quote`（每房型一次） | Front Desk / Kamra Agent | **是** | 200 |
| 剩余房量 | `kamra.api.availability_calendar`（`days=1`） | Front Desk / Kamra Agent | **是** | 200 |
| 营业日期 | `kamra.api.front_desk_snapshot` → `business_date` | Front Desk / Night Auditor / Kamra Agent / Finance / Revenue Manager | **是** | 200 |
| 营业日期（专用，备选） | `kamra.reports.business_date` | 2.8.9 新增 | **否**（不在 scope） | 200（用当前 key） |
| 剩余房量（见 §4，不采用） | `kamra.api.available_rooms` | Front Desk / Kamra Agent | **否** | 200 |
| 剩余房量（SIU 明细，不采用） | `kamra.api.inventory_availability` | + Revenue Manager / Hotel Admin | **否** | 200 |
| 逐夜房价解释（不用） | `kamra.rates.rate_calendar` | Front Desk / Revenue Manager / Hotel Admin / Kamra Agent | **否** | 200 |
| 公开预订页 | `kamra.public_api.showcase` / `search_stay` | 免登录但要求 `booking_engine_enabled=1` | — | 417 被拒 |

### 2.2 酒店信息 `apps.property_profile`（实测原始返回）

```json
{"property":"示例酒店","name":"示例酒店","legal_name":"示例酒店",
 "logo_url":"http://logo-host.example.internal:8080/files/logo.png",
 "address":{"line":null,"city":"示例市","state":"示例省","country":"China","postal_code":null},
 "phone":"+86 13800000000","email":null,"website":null,"tax_id":null,
 "currency":"CNY","locale":"en-US","language":"en","timezone":"Asia/Shanghai",
 "checkin_time":"14:00:00","checkout_time":"12:00:00"}
```

- **坑 1（必须处理）**：`logo_url` 的 origin 是服务端配置的 `http://logo-host.example.internal:8080`，客户端**不可达**（000）。同一路径在配置地址 `http://pms.example.local:8080` 下 200 且免鉴权。→ **客户端把 `logo_url` 重写为"设置页配置的 PMS origin + path + query"**；取不到时显示默认占位图形。
- `currency: CNY`，税额 `0`（当前 0% 税）；`name` 即酒店展示名；`locale` 是 `en-US`，中文日期格式由客户端按 `YYYY年MM月DD日 星期X` 生成，不用 `locale`。

### 2.3 房型 `api.booking_options`（实测）

入参 `{"property":"示例酒店"}`。返回 `room_types[]`，顺序即排序（`base_price asc, room_type_name asc`）：

| room_type (docname) | room_type_name | base_price | adults_capacity | children_capacity | room_category |
|---|---|---|---|---|---|
| 示例酒店-RT01 | 特价房 | 100.0 | 2 | 1 | Private |
| 示例酒店-RT02 | 标准大床房 | 120.0 | 2 | 1 | Private |
| 示例酒店-RT03 | 豪华大床房 | 140.0 | 2 | 1 | Private |
| 示例酒店-RT04 | 标准双床房 | 160.0 | 2 | 1 | Private |
| 示例酒店-RT05 | 棋牌房 | 180.0 | 4 | 1 | Private |
| 示例酒店-RT06 | 家庭房 | 200.0 | 2 | 1 | Private |
| 示例酒店-RT07 | 三床房 | 220.0 | 3 | 1 | Private |

- 2.8.9 额外返回 `max_total_occupants`、`can_set_rate`、`meal_plans`、`rate_plans`、`companies`、`travel_agents`、`experiences`、`property`（政策）、`ota_channels`、`ota_commission`，价牌只用 `room_types[]`。
- **无床型/面积/景观字段**（`bed_type`、`room_view` 不在其中，且无面积字段）→ v1 不展示补充信息。
- **坑 2**：`家庭房`（RT06）有房型记录与报价（示例价 200），但**房间数 0 / SIU 0 条**（`total_rooms: 0`，`available_rooms: []`）→ 按规则展示为「已售罄 · 0 间」。

### 2.4 当日价格 `api.get_quote`（实测）

入参：`{"property":"示例酒店","room_type":"<docname>","check_in_date":"<营业日>","check_out_date":"<营业日+1>","adults":2,"children":0}`

实测 2026-12-18→19 结果：全部 200，返回价格与 `base_price` 一致（当日无季节/需求加价；示例值 100 / 120 / 140 / 160 / 180 / 200 / 220）。

关键返回字段（2.8.9 实际 keys）：

| 字段 | 实测值示例 | 用途 |
|---|---|---|
| `amount_after_tax` | `100.0` | **价牌展示价（含税总价，1 晚）** |
| `amount_before_tax` | `100.0` | 参考 |
| `tax_amount` / `tax_percent` | `0.0` / `0.0` | 税率 0 时不单独展示 |
| `currency` | `"CNY"` | 符号 ¥（与 `property_profile.currency` 一致） |
| `nights` | `1` | — |
| `nightly[]` | `[{"date":"2026-12-18","rate":100.0,"gst_rate":0.0,"demand_premium_pct":0,"occupancy":33.3}]` | 逐夜明细；`rate` 为净价/含税取决于 `tax_included` |
| `tax_included` | `true` | 报价含税 |
| `stay_rules.minimum_nights` | `0` | >1 表示该日有连住限制（当前全部 0/无限制） |
| `stay_rules.season/non_refundable/is_holiday` | `null/false/false` | 当前无季节限制 |
| `quoted_at` | 时间戳 | 报价时刻 |

2.8.9 相比 2.7.9 多出：`cleaning_fee`、`extras_levy`、`levy_included`、`levy_label`、`levy_on_extras`、`rounding_adjustment`、`tax_included`、`cancellation`、`advance`、`long_stay`、`package`、`voucher`、`rate_plan`、`day_use`、`is_holiday` 等；客户端只强依赖上表字段。

### 2.5 剩余房量 `api.availability_calendar`（实测）

入参：`{"property":"示例酒店","start_date":"<营业日>","days":1}`

返回：`{"start":"2026-12-18","days":1,"dates":["2026-12-18"],"room_types":[{"room_type":"示例酒店-RT01","room_type_name":"特价房","total_rooms":2,"cells":[{"date":"2026-12-18","available":2,"rate":100.0}]}, …]}`

示例（非真实库存，仅示意结构）：RT01 2、RT02 6、RT03 5、RT04 3、RT05 1、RT06 0、RT07 4

- 用 `room_types[].room_type`（docname）与 `booking_options.room_types[].name` 关联；缺项按 0 处理。
- 2.8.9 多了 `dates` 字段；`cells[].rate` 是 2 成人牌价（仅供参考，价牌展示价以 `get_quote.amount_after_tax` 为准）。

### 2.6 营业日期 `api.front_desk_snapshot`（实测）

入参：`{"property":"示例酒店"}` → 返回 keys：`arrivals, business_date, date, departures, in_house, minutes_saved_30d, rooms`，实测 `business_date: "2026-12-18"`，`date: "2026-12-18"`。

- 负载较重（会返回当日到/离店、在住、30 间房）→ **降频调用**（例如每 5 分钟一次，或检测到跨零点/刷新失败恢复时），不随 60s 轮询。
- 专用接口 `kamra.reports.business_date`（实测 `{"property","business_date","calendar_date"}`）更轻，但不在 `frontdesk.read` scope 内；若选方案 B 则改用它，可每次轮询都调。

---

## 3. 调用编排（每轮刷新，方案 A）

```
1. POST kamra.public_api.default_property                      （仅首次/设置变化时，取 property）
2. POST kamra.apps.property_profile      {property}            （酒店名/LOGO/币种；首次+低频，失败保留缓存）
3. POST kamra.api.availability_calendar  {property, start_date=营业日, days=1}   （房量）
4. POST kamra.api.booking_options        {property}            （房型+排序；首次+低频）
5. 对每个房型（room_types 顺序）：
   POST kamra.api.get_quote {property, room_type, check_in_date=营业日, check_out_date=+1, adults=2, children=0}
6. 每 5 分钟 / 跨日：POST kamra.api.front_desk_snapshot {property} → business_date
```

- 单房型 `get_quote` 失败只影响该房型（价格显示「—」或沿用上次成功值），整屏不崩。
- 并发上限 4；同一时刻只允许一轮刷新（前端互斥 + Rust 侧也可加锁）。
- 价格展示：`¥100`（整数无小数时省略 `.00`；有小数保留 2 位）；金额右对齐固定列宽，位数变化不挤动布局。
- 超时：连接 5s / 总 15s。401/403 视为认证异常，保留上次数据并显示"连接异常"。

---

## 4. 剩余房量口径实测对比（关键发现）

实测当日，`inventory_availability`（逐 SIU 明细）、`available_rooms`、`availability_calendar` 三种口径在某一房型（RT01）上出现差异（其余房型一致）：

- 该房型存在 1 间**已确认但尚未排房**的当日预订（`room = null`），另有 1 间停用房与若干在住/当日退房房间。
- 该房型"今晚可卖给新客"的真实房量 = 空闲可售房间数 − 未排房预订占用数。

| 口径 | RT01 结果 | 判定 |
|---|---|---|
| `api.availability_calendar.cells[0].available` | 与真实可售一致 | ✅ 已计入未排房预订（采用） |
| `api.available_rooms` 数组长度 | 多 1 间 | ❌ 未排房预订对非整栋房型不扣减 |
| `api.inventory_availability` sellable 计数 | 多 1 间 | ❌ 同上 |
| 其余房型 | 三者一致 | — |

**结论**：价牌的"剩余房量"采用 `availability_calendar.cells[0].available`。它是 `frontdesk.read` 服务账号可调用的接口，**方案 A 的接口闭环成立**。此对比也说明不能自己用"总房数 − 已入住"推算可售房量（还要考虑停用房、当日退房可再售、未排房预订等情况）。

> 备注：2.8.9 的日历口径行为由单日数据 + 2.7.9 源码对照得出（实测 + 推断），已足以定接口；后续若酒店启用更多团队/排房规则，建议定期复核一次。

---

## 5. 认证方案与安全建议

### 5.1 当前凭据

- 当前联调用的 `api_key / api_secret` 实测为全角色权限（**能跑通全部接口**），仅用于联调与开发验证。客户端只需要这一对 API Key + API Secret，**不需要**账号、用户名或密码。
- **建议（非阻塞）**：正式部署前请 IT 在服务端生成一对专用凭据（服务账号，只开 `frontdesk.read` + 物业 `示例酒店`），把新的 Key / Secret 填进设置页即可：
  ```python
  from kamra.service_accounts import create_service_account
  create_service_account("电子价牌", ["frontdesk.read"], ["示例酒店"])
  # 返回 api_key / api_secret（仅显示一次）；可用 rotate_service_account_key / revoke_service_account 管理
  ```
  本客户端用到的 5 个接口全部在该 scope 内；`whoami` / `ping` / `default_property` 免登录。联调用的 Key / Secret 不写入任何代码与配置文件（运行时只存 Windows 凭据管理器）。
- 若后续换专用凭据：同一 Token 头，只需在设置页换 Key / Secret，客户端代码零改动。

### 5.2 凭据存储与使用约束（实现约定）

- 只存 **Windows Credential Manager**（Rust 侧 `keyring`，target 如 `kamra-priceboard:token`，值为 `api_key:api_secret`）；Tauri Store 仅存非敏感配置（PMS 地址、间隔、阈值、显示器、置顶/全屏、property 名）。
- 全部 HTTP 在 Rust 侧 `reqwest` 发出；前端只通过最少 IPC 拿结构化数据（`get_board_snapshot`、`test_connection`、`save_credentials` 等）；API 不回传 secret（仅返回 `has_secret: bool`）。
- 日志脱敏 `Authorization`；错误只保留 HTTP 状态码 + Frappe `exc_type`/可读 `message`（去掉 `_server_messages` 里的堆栈与 `__frappe_exc_id`）。
- 无 Token 过期/刷新（Frappe API key 长期有效，靠轮换/吊销）；401 时提示"认证失效，请到设置页更新 API 凭据"。

### 5.3 设置页"连接测试"顺序

1. `POST /api/method/kamra.api.whoami`（带 Token）→ 200 且 `user != "Guest"` → 凭据有效，可显示 `user`；
2. `POST /api/method/kamra.apps.property_profile {property}` → 200 → 物业/权限正常；
3. 失败时按 401（凭据无效）/ 403（scope 或角色不足）/ 417（业务校验，如物业名不存在）/ 超时 分类提示。

---

## 6. 待确认（5 项，均有默认值）

| # | 问题 | 默认（无异议即按此做） |
|---|---|---|
| 1 | 联调凭据用当前的全角色 key，还是直接换 `frontdesk.read` 服务凭据？ | 先用当前 key 联调；正式安装前可无缝换成服务凭据（同一 Token 头，设置页只改 Key / Secret） |
| 2 | 「家庭房」0 间房仍显示为「已售罄 · 0 间」？ | 是（符合"售罄房型必须保留"） |
| 3 | 房型顺序沿用 PMS `base_price` 升序（示例 100→220）？ | 是；设置页可后续加"升序/降序"开关（默认升序） |
| 4 | 营业日期用 PMS `business_date`（夜审后领先日历日），PMS 不可达时回退本机日期并显示"连接异常"？ | 是 |
| 5 | 价格 = `amount_after_tax`（1 晚、2 成人、仅房费、含税），CNY 显示为 `¥100`？ | 是 |
