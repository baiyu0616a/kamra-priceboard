<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useWindowManager } from "../composables/useWindowManager";
import { useTheme } from "../composables/useTheme";
import {
  clearCredentials,
  credentialStatus,
  isTauriRuntime,
  saveCredentials,
  testConnection,
} from "../services/pms";
import { getAutostartEnabled, setAutostartEnabled } from "../services/autostart";
import { getSettings, saveSettings } from "../services/window";
import { DEFAULT_SETTINGS, type AppSettings, type ThemeMode, type TitleFont } from "../types/window";
import type { TestResult } from "../types/pms";

/**
 * 设置页：覆盖在展示页之上（展示页保持挂载与运行），返回后恢复之前的展示状态。
 * 非敏感配置存 Tauri Store；API 凭据只写 Windows 凭据管理器，输入框保存后即清空。
 */
const emit = defineEmits<{
  (e: "back"): void;
  (e: "saved", settings: AppSettings): void;
}>();

const wm = useWindowManager();
const { state: wmState } = wm;
const theme = useTheme();

interface ThemeOption {
  value: ThemeMode;
  label: string;
  hint: string;
}

const themeOptions: readonly ThemeOption[] = [
  { value: "auto", label: "自动", hint: "白天浅色 · 夜晚深色" },
  { value: "light", label: "浅色", hint: "固定暖白" },
  { value: "dark", label: "深色", hint: "固定深色" },
];

const titleFontOptions: readonly { value: TitleFont; label: string }[] = [
  { value: "default", label: "默认（系统字体）" },
  { value: "kebao", label: "可画榜书 CN（内置）" },
];

/** 自动主题的当前计算说明（已保存坐标下）。 */
const sunSummary = computed(() => {
  const s = theme.state;
  if (s.polar === "day") return "当前坐标今日为极昼：自动模式保持浅色";
  if (s.polar === "night") return "当前坐标今日为极夜：自动模式保持深色";
  if (s.sunrise && s.sunset) {
    return `今日日出 ${s.sunrise} · 日落 ${s.sunset}（自动模式：白天浅色，夜晚深色）`;
  }
  return "自动模式将按所在地日出/日落切换（保存后按新坐标计算）";
});

const loading = ref(true);
const saving = ref(false);
const formError = ref("");
const savedNotice = ref("");

const credentialsSaved = ref(false);
const credentialsBusy = ref(false);
const autostartActual = ref(false);

const testing = ref(false);
const testResult = ref<TestResult | null>(null);

const form = reactive({
  pmsUrl: "",
  property: "",
  apiKey: "",
  apiSecret: "",
  refreshIntervalSecs: 60,
  tightThreshold: 2,
  preferredMonitor: null as number | null,
  alwaysOnTop: true,
  fullscreen: true,
  autostart: false,
  themeMode: "auto" as ThemeMode,
  titleFont: "default" as TitleFont,
  latitude: 23.6848,
  longitude: 113.0562,
  maxRoomsPerPage: 6,
  checkoutTime: "12:00",
});

interface MonitorOption {
  value: number | null;
  label: string;
}

const monitorOptions = computed<MonitorOption[]>(() => {
  const list: MonitorOption[] = [];
  const monitors = wmState.monitors;
  if (monitors.length === 0) {
    list.push({ value: null, label: "主显示器" });
    list.push({ value: 1, label: "第二显示器（推荐，未连接时回退主屏）" });
    return list;
  }
  for (const m of monitors) {
    list.push({
      value: m.index,
      label: `第 ${m.index + 1} 台 · ${m.name ?? "显示器"} · ${m.width}×${m.height}${
        m.isPrimary ? " · 主屏" : ""
      }`,
    });
  }
  const pref = form.preferredMonitor;
  if (pref !== null && !monitors.some((m) => m.index === pref)) {
    list.push({
      value: pref,
      label: `第 ${pref + 1} 台（当前未连接 · 自动回退主显示器）`,
    });
  }
  return list;
});

function errorText(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "操作失败，请重试";
}

function validate(includeCredentials: boolean): string {
  const url = form.pmsUrl.trim();
  if (!url) return "请填写 PMS 服务地址";
  if (!/^https?:\/\/[^/\s]+/i.test(url)) return "PMS 服务地址需以 http:// 或 https:// 开头";
  const interval = Number(form.refreshIntervalSecs);
  if (!Number.isFinite(interval) || !Number.isInteger(interval) || interval < 10 || interval > 3600) {
    return "自动刷新间隔需为 10–3600 之间的整数（秒）";
  }
  const threshold = Number(form.tightThreshold);
  if (!Number.isFinite(threshold) || !Number.isInteger(threshold) || threshold < 0 || threshold > 50) {
    return "库存紧张阈值需为 0–50 之间的整数";
  }
  const lat = Number(form.latitude);
  const lon = Number(form.longitude);
  if (!Number.isFinite(lat) || lat < -90 || lat > 90) {
    return "所在地纬度需为 -90 至 90 之间的数字";
  }
  if (!Number.isFinite(lon) || lon < -180 || lon > 180) {
    return "所在地经度需为 -180 至 180 之间的数字";
  }
  const perPage = Number(form.maxRoomsPerPage);
  if (!Number.isFinite(perPage) || !Number.isInteger(perPage) || perPage < 1 || perPage > 20) {
    return "单页最大房型数需为 1–20 之间的整数";
  }
  const checkout = form.checkoutTime.trim();
  const co = /^(\d{1,2}):(\d{2})$/.exec(checkout);
  if (!co || Number(co[1]) > 23 || Number(co[2]) > 59) {
    return "退房钟点时间格式应为 24 小时制 HH:MM（例如 12:00）";
  }
  if (includeCredentials) {
    const hasKey = form.apiKey.trim().length > 0;
    const hasSecret = form.apiSecret.trim().length > 0;
    if (hasKey !== hasSecret) return "API Key 与 API Secret 需同时填写（或同时留空以沿用已保存凭据）";
  }
  return "";
}

function applySettingsToForm(settings: AppSettings): void {
  form.pmsUrl = settings.pmsUrl;
  form.property = settings.property;
  form.refreshIntervalSecs = settings.refreshIntervalSecs;
  form.tightThreshold = settings.tightThreshold;
  form.preferredMonitor = settings.preferredMonitor;
  form.alwaysOnTop = settings.alwaysOnTop;
  form.fullscreen = settings.fullscreen;
  form.themeMode = settings.themeMode;
  form.titleFont = settings.titleFont;
  form.latitude = settings.latitude;
  form.longitude = settings.longitude;
  form.maxRoomsPerPage = settings.maxRoomsPerPage;
  form.checkoutTime = settings.checkoutTime;
}

async function loadAll(): Promise<void> {
  loading.value = true;
  try {
    if (!isTauriRuntime()) {
      applySettingsToForm({ ...DEFAULT_SETTINGS });
      return;
    }
    const [settings, cred, auto] = await Promise.all([
      getSettings(),
      credentialStatus().catch(() => ({ hasCredentials: false })),
      getAutostartEnabled(),
    ]);
    applySettingsToForm(settings);
    credentialsSaved.value = cred.hasCredentials;
    autostartActual.value = auto;
    form.autostart = auto;
  } catch (err) {
    formError.value = errorText(err);
  } finally {
    loading.value = false;
  }
}

async function handleTest(): Promise<void> {
  if (testing.value) return;
  savedNotice.value = "";
  const url = form.pmsUrl.trim();
  if (!url || !/^https?:\/\/[^/\s]+/i.test(url)) {
    formError.value = "请先填写正确的 PMS 服务地址（http:// 或 https:// 开头）";
    return;
  }
  const hasKey = form.apiKey.trim().length > 0;
  const hasSecret = form.apiSecret.trim().length > 0;
  if (hasKey !== hasSecret) {
    formError.value = "API Key 与 API Secret 需同时填写（或同时留空以测试已保存凭据）";
    return;
  }
  formError.value = "";
  testing.value = true;
  testResult.value = null;
  try {
    if (!isTauriRuntime()) {
      testResult.value = {
        ok: false,
        steps: [{ name: "network", label: "网络连接", ok: false, detail: "浏览器预览模式无 Tauri IPC，请在桌面程序中测试" }],
        property: null,
        hotelName: null,
        errorKind: "config",
      };
      return;
    }
    testResult.value = await testConnection({
      pmsUrl: url,
      property: form.property.trim(),
      apiKey: form.apiKey,
      apiSecret: form.apiSecret,
    });
    if (testResult.value.ok) {
      savedNotice.value = "";
    }
  } catch (err) {
    formError.value = errorText(err);
  } finally {
    testing.value = false;
  }
}

async function handleSave(): Promise<void> {
  if (saving.value) return;
  savedNotice.value = "";
  const err = validate(true);
  if (err) {
    formError.value = err;
    return;
  }
  formError.value = "";
  saving.value = true;
  try {
    if (!isTauriRuntime()) {
      savedNotice.value = "浏览器预览模式：设置未持久化";
      return;
    }
    if (form.apiKey.trim() && form.apiSecret.trim()) {
      const status = await saveCredentials(form.apiKey, form.apiSecret);
      credentialsSaved.value = status.hasCredentials;
      form.apiKey = "";
      form.apiSecret = "";
    }
    if (form.autostart !== autostartActual.value) {
      const actual = await setAutostartEnabled(form.autostart);
      autostartActual.value = actual;
      form.autostart = actual;
    }
    const payload: AppSettings = {
      pmsUrl: form.pmsUrl.trim().replace(/\/+$/, ""),
      property: form.property.trim(),
      refreshIntervalSecs: Math.trunc(Number(form.refreshIntervalSecs)),
      tightThreshold: Math.trunc(Number(form.tightThreshold)),
      preferredMonitor: form.preferredMonitor,
      alwaysOnTop: form.alwaysOnTop,
      fullscreen: form.fullscreen,
      themeMode: form.themeMode,
      titleFont: form.titleFont,
      latitude: Number(form.latitude),
      longitude: Number(form.longitude),
      maxRoomsPerPage: Math.trunc(Number(form.maxRoomsPerPage)),
      checkoutTime: form.checkoutTime.trim().padStart(5, "0"),
    };
    const saved = await saveSettings(payload);
    applySettingsToForm(saved);
    savedNotice.value = "设置已保存并已生效";
    emit("saved", saved);
  } catch (err) {
    formError.value = errorText(err);
  } finally {
    saving.value = false;
  }
}

async function handleClearCredentials(): Promise<void> {
  if (credentialsBusy.value) return;
  credentialsBusy.value = true;
  savedNotice.value = "";
  try {
    if (!isTauriRuntime()) {
      savedNotice.value = "浏览器预览模式：无凭据可清除";
      return;
    }
    const status = await clearCredentials();
    credentialsSaved.value = status.hasCredentials;
    savedNotice.value = "已清除保存的 API 凭据";
    emit("saved", await getSettings());
  } catch (err) {
    formError.value = errorText(err);
  } finally {
    credentialsBusy.value = false;
  }
}

onMounted(() => {
  void wm.refresh();
  void loadAll();
});
</script>

<template>
  <section class="settings" role="region" aria-label="设置">
    <div class="settings__inner scrollable">
      <header class="settings__head">
        <div>
          <h1 class="settings__title">设置</h1>
          <p class="settings__sub">
            配置保存在本机；API Key / Secret 仅写入 Windows 凭据管理器，不写入配置文件或日志。
          </p>
        </div>
        <button type="button" class="btn btn--ghost" @click="emit('back')">‹ 返回展示页面</button>
      </header>

      <p v-if="loading" class="settings__loading">正在读取当前配置…</p>

      <template v-else>
        <!-- PMS 连接与认证 -->
        <section class="sec">
          <h2 class="sec__title">PMS 连接</h2>

          <div class="field">
            <label class="field__label" for="set-pms-url">PMS 服务地址</label>
            <div class="field__control">
              <input
                id="set-pms-url"
                v-model="form.pmsUrl"
                class="input"
                type="url"
                inputmode="url"
                placeholder="http://pms.example.local:8080"
                spellcheck="false"
                autocomplete="off"
              />
              <p class="field__hint">KamraPMS 的访问地址（含端口，不含 /api 等路径）</p>
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-property">物业名称</label>
            <div class="field__control">
              <input
                id="set-property"
                v-model="form.property"
                class="input"
                type="text"
                placeholder="留空自动获取"
                spellcheck="false"
                autocomplete="off"
              />
              <p class="field__hint">即 KamraPMS 中的 Property 名称；留空时自动取默认物业</p>
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-api-key">API Key</label>
            <div class="field__control">
              <input
                id="set-api-key"
                v-model="form.apiKey"
                class="input"
                type="password"
                placeholder="留空表示不修改"
                spellcheck="false"
                autocomplete="new-password"
              />
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-api-secret">API Secret</label>
            <div class="field__control">
              <input
                id="set-api-secret"
                v-model="form.apiSecret"
                class="input"
                type="password"
                placeholder="留空表示不修改"
                spellcheck="false"
                autocomplete="new-password"
              />
              <p class="field__hint">
                仅需 API Key 与 API Secret 两项，无需账号或密码。凭据状态：
                <span v-if="credentialsSaved" class="tag tag--ok">已保存到 Windows 凭据管理器</span>
                <span v-else class="tag tag--muted">未保存</span>
                <button
                  v-if="credentialsSaved"
                  type="button"
                  class="link-btn"
                  :disabled="credentialsBusy"
                  @click="handleClearCredentials"
                >
                  清除已保存凭据
                </button>
              </p>
            </div>
          </div>

          <div class="field">
            <span class="field__label">连接测试</span>
            <div class="field__control">
              <div class="test-row">
                <button type="button" class="btn" :disabled="testing" @click="handleTest">
                  {{ testing ? "正在测试…" : "连接测试" }}
                </button>
                <span class="field__hint field__hint--inline">
                  使用当前填写的地址与凭据（凭据留空时使用已保存凭据），不会保存任何内容
                </span>
              </div>

              <div v-if="testResult" class="test-result" :class="testResult.ok ? 'is-ok' : 'is-bad'">
                <div class="test-result__head">
                  {{ testResult.ok ? "连接正常" : "连接失败" }}
                  <span v-if="testResult.ok && testResult.hotelName" class="test-result__hotel">
                    · {{ testResult.hotelName }}
                  </span>
                </div>
                <ul class="test-result__steps">
                  <li v-for="step in testResult.steps" :key="step.name" class="test-step">
                    <span class="test-step__mark" :class="step.ok ? 'is-ok' : 'is-bad'">
                      {{ step.ok ? "✓" : "✕" }}
                    </span>
                    <span class="test-step__label">{{ step.label }}</span>
                    <span class="test-step__detail">{{ step.detail }}</span>
                  </li>
                </ul>
              </div>
            </div>
          </div>
        </section>

        <!-- 刷新与库存 -->
        <section class="sec">
          <h2 class="sec__title">刷新与库存</h2>

          <div class="field">
            <label class="field__label" for="set-interval">自动刷新间隔</label>
            <div class="field__control">
              <div class="inline-control">
                <input
                  id="set-interval"
                  v-model.number="form.refreshIntervalSecs"
                  class="input input--num"
                  type="number"
                  min="10"
                  max="3600"
                  step="1"
                />
                <span class="unit">秒</span>
              </div>
              <p class="field__hint">范围 10–3600 秒，默认 60 秒；首次启动立即获取一次</p>
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-threshold">库存紧张阈值</label>
            <div class="field__control">
              <div class="inline-control">
                <input
                  id="set-threshold"
                  v-model.number="form.tightThreshold"
                  class="input input--num"
                  type="number"
                  min="0"
                  max="50"
                  step="1"
                />
                <span class="unit">间及以下为「紧张」</span>
              </div>
              <p class="field__hint">
                0 间＝已售罄（灰色）；1–{{ form.tightThreshold ?? 0 }} 间＝紧张（暖橙）；其余＝充足（鼠尾草绿）。售罄房型始终保留展示
              </p>
            </div>
          </div>
        </section>

        <!-- 外观 -->
        <section class="sec">
          <h2 class="sec__title">外观</h2>

          <div class="field">
            <span class="field__label">主题模式</span>
            <div class="field__control">
              <div class="segmented" role="radiogroup" aria-label="主题模式">
                <button
                  v-for="opt in themeOptions"
                  :key="opt.value"
                  type="button"
                  class="segmented__btn"
                  :class="{ 'segmented__btn--active': form.themeMode === opt.value }"
                  role="radio"
                  :aria-checked="form.themeMode === opt.value"
                  @click="form.themeMode = opt.value"
                >
                  <span class="segmented__label">{{ opt.label }}</span>
                  <span class="segmented__hint">{{ opt.hint }}</span>
                </button>
              </div>
              <p class="field__hint">
                {{ sunSummary }}
                <template v-if="form.themeMode !== 'auto'">
                  · 手动模式将覆盖自动选择，保存后固定为{{ form.themeMode === "light" ? "浅色" : "深色" }}。
                </template>
              </p>
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-title-font">标题字体</label>
            <div class="field__control">
              <select id="set-title-font" v-model="form.titleFont" class="input select">
                <option v-for="opt in titleFontOptions" :key="opt.value" :value="opt.value">
                  {{ opt.label }}
                </option>
              </select>
              <p class="field__hint">
                作用于酒店名称与「今日房价」标题；默认保持现有系统字体，可切换为内置「可画榜书 CN」
              </p>
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-max-rooms">单页最大房型数</label>
            <div class="field__control">
              <div class="inline-control">
                <input
                  id="set-max-rooms"
                  v-model.number="form.maxRoomsPerPage"
                  class="input input--num"
                  type="number"
                  min="1"
                  max="20"
                  step="1"
                />
                <span class="unit">个 / 页</span>
              </div>
              <p class="field__hint">
                默认 6 个。房型数量超过该值时自动分页轮播（约 7 秒一页，底部圆点指示）；屏幕高度放不下时会进一步减少每页数量，保证卡片可读、不截断
              </p>
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-checkout-time">退房钟点时间</label>
            <div class="field__control">
              <div class="inline-control">
                <input
                  id="set-checkout-time"
                  v-model="form.checkoutTime"
                  class="input input--time"
                  type="text"
                  inputmode="numeric"
                  maxlength="5"
                  placeholder="12:00"
                  spellcheck="false"
                  autocomplete="off"
                />
                <span class="unit">24 小时制 HH:MM</span>
              </div>
              <p class="field__hint">
                默认 12:00，显示在价牌页脚（如「退房时间 12:00」）；仅用于展示，不改变房价与房量的取数日期（仍以 KamraPMS 营业日期为准）
              </p>
            </div>
          </div>

          <div class="field">
            <label class="field__label" for="set-lat">所在地坐标</label>
            <div class="field__control">
              <div class="inline-control">
                <span class="unit">纬度</span>
                <input
                  id="set-lat"
                  v-model.number="form.latitude"
                  class="input input--num"
                  type="number"
                  step="0.0001"
                  min="-90"
                  max="90"
                />
                <span class="unit">经度</span>
                <input
                  v-model.number="form.longitude"
                  class="input input--num"
                  type="number"
                  step="0.0001"
                  min="-180"
                  max="180"
                  aria-label="所在地经度"
                />
              </div>
              <p class="field__hint">
                自动主题据此计算本地日出/日落（纯本地计算，不联网）；默认示例位置（23.6848, 113.0562）
              </p>
            </div>
          </div>
        </section>

        <!-- 窗口与显示 -->
        <section class="sec">
          <h2 class="sec__title">窗口与显示</h2>

          <div class="field">
            <label class="field__label" for="set-monitor">默认展示显示器</label>
            <div class="field__control">
              <select id="set-monitor" v-model="form.preferredMonitor" class="input select">
                <option v-for="opt in monitorOptions" :key="String(opt.value)" :value="opt.value">
                  {{ opt.label }}
                </option>
              </select>
              <p class="field__hint">
                启动时优先定位到所选显示器；未连接或已拔除时自动回退主显示器（当前检测到
                {{ wmState.monitors.length }} 台）
              </p>
            </div>
          </div>

          <div class="field">
            <span class="field__label">窗口置顶</span>
            <div class="field__control field__control--row">
              <button
                type="button"
                class="switch"
                role="switch"
                :aria-checked="form.alwaysOnTop"
                :class="{ 'switch--on': form.alwaysOnTop }"
                @click="form.alwaysOnTop = !form.alwaysOnTop"
              >
                <i class="switch__knob"></i>
              </button>
              <span class="field__hint field__hint--inline">窗口始终保持在最前，与全屏相互独立</span>
            </div>
          </div>

          <div class="field">
            <span class="field__label">全屏模式</span>
            <div class="field__control field__control--row">
              <button
                type="button"
                class="switch"
                role="switch"
                :aria-checked="form.fullscreen"
                :class="{ 'switch--on': form.fullscreen }"
                @click="form.fullscreen = !form.fullscreen"
              >
                <i class="switch__knob"></i>
              </button>
              <span class="field__hint field__hint--inline">无边框全屏覆盖所选显示器（退出全屏后仍保持无边框窗口）</span>
            </div>
          </div>

          <div class="field">
            <span class="field__label">开机自启动</span>
            <div class="field__control field__control--row">
              <button
                type="button"
                class="switch"
                role="switch"
                :aria-checked="form.autostart"
                :class="{ 'switch--on': form.autostart }"
                @click="form.autostart = !form.autostart"
              >
                <i class="switch__knob"></i>
              </button>
              <span class="field__hint field__hint--inline">
                Windows 登录后自动启动并直接进入价牌展示（保存后生效）
              </span>
            </div>
          </div>
        </section>

        <p v-if="formError" class="banner banner--error" role="alert">{{ formError }}</p>
        <p v-if="savedNotice" class="banner banner--ok" role="status">{{ savedNotice }}</p>

        <footer class="settings__actions">
          <button type="button" class="btn btn--primary" :disabled="saving" @click="handleSave">
            {{ saving ? "正在保存…" : "保存设置" }}
          </button>
          <button type="button" class="btn" @click="emit('back')">返回展示页面</button>
        </footer>
      </template>
    </div>
  </section>
</template>

<style scoped>
.settings {
  position: fixed;
  inset: 0;
  z-index: 400;
  background: var(--color-bg-page);
  overflow: hidden;
}

.settings__inner {
  height: 100%;
  overflow-y: auto;
  padding: var(--page-pad-y) var(--page-pad-x) 32px;
  display: flex;
  flex-direction: column;
  gap: 16px;
  max-width: 860px;
  margin: 0 auto;
}

.settings__head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}

.settings__title {
  margin: 0;
  font-size: clamp(22px, 3vmin, 28px);
  font-weight: 650;
  letter-spacing: 0.03em;
}

.settings__sub {
  margin: 6px 0 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--color-text-secondary);
  max-width: 520px;
}

.settings__loading {
  margin: 24px 0;
  color: var(--color-text-secondary);
  font-size: 14px;
}

.sec {
  background: var(--color-bg-card);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-lg);
  padding: clamp(16px, 2.6vmin, 24px);
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.sec__title {
  margin: 0;
  font-size: 15px;
  font-weight: 650;
  letter-spacing: 0.04em;
  color: var(--color-text-price);
}

.field {
  display: grid;
  grid-template-columns: 152px minmax(0, 1fr);
  gap: 6px 16px;
  align-items: start;
}

@media (max-width: 560px) {
  .field {
    grid-template-columns: 1fr;
  }
}

.field__label {
  padding-top: 9px;
  font-size: 14px;
  font-weight: 550;
  color: var(--color-text-primary);
}

.field__control {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field__control--row {
  flex-direction: row;
  align-items: center;
  gap: 10px;
  min-height: 38px;
}

.field__hint {
  margin: 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--color-text-secondary);
}

.field__hint--inline {
  flex: 1 1 auto;
}

.input {
  width: 100%;
  height: 38px;
  padding: 0 12px;
  border: 1px solid var(--color-border-strong);
  border-radius: 9px;
  background: var(--color-input-bg);
  color: var(--color-text-primary);
  font: inherit;
  font-size: 14px;
  transition: border-color 0.15s ease, box-shadow 0.15s ease;
  user-select: text;
  -webkit-user-select: text;
}

.input::placeholder {
  color: var(--color-placeholder);
}

.input:focus {
  outline: none;
  border-color: var(--color-sage-soft);
  box-shadow: 0 0 0 3px var(--color-focus-ring);
}

.input--num {
  width: 110px;
  font-variant-numeric: tabular-nums;
}

.input--time {
  width: 96px;
  text-align: center;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.06em;
}

.select {
  appearance: none;
  -webkit-appearance: none;
  padding-right: 34px;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='8' viewBox='0 0 12 8'%3E%3Cpath d='M1 1.5 6 6.5l5-5' fill='none' stroke='%2385877e' stroke-width='1.6' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 12px center;
}

.inline-control {
  display: flex;
  align-items: center;
  gap: 8px;
}

.unit {
  font-size: 13px;
  color: var(--color-text-secondary);
}

.test-row {
  display: flex;
  align-items: center;
  gap: 12px;
  flex-wrap: wrap;
}

.test-result {
  margin-top: 2px;
  border-radius: 12px;
  padding: 12px 14px;
  border: 1px solid var(--color-border);
  background: var(--color-bg-page);
}

.test-result.is-ok {
  border-color: var(--color-ok-soft-border);
  background: var(--color-ok-soft-bg);
}

.test-result.is-bad {
  border-color: var(--color-warn-border);
  background: var(--color-warn-bg);
}

.test-result__head {
  font-size: 14px;
  font-weight: 650;
  margin-bottom: 8px;
}

.test-result.is-ok .test-result__head {
  color: var(--color-ok-fg);
}

.test-result.is-bad .test-result__head {
  color: var(--color-tight-fg);
}

.test-result__hotel {
  font-weight: 500;
}

.test-result__steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.test-step {
  display: grid;
  grid-template-columns: 18px 64px minmax(0, 1fr);
  gap: 6px;
  font-size: 13px;
  line-height: 1.5;
  align-items: baseline;
}

.test-step__mark {
  font-weight: 700;
}

.test-step__mark.is-ok {
  color: var(--color-ok-fg);
}

.test-step__mark.is-bad {
  color: var(--color-danger);
}

.test-step__label {
  color: var(--color-text-secondary);
}

.test-step__detail {
  color: var(--color-text-primary);
  word-break: break-word;
}

.tag {
  display: inline-block;
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
}

.tag--ok {
  background: var(--color-ok-bg);
  color: var(--color-ok-fg);
}

.tag--muted {
  background: var(--color-soldout-bg);
  color: var(--color-soldout-fg);
}

.link-btn {
  border: 0;
  background: none;
  padding: 0;
  margin-left: 10px;
  font-size: 12px;
  color: var(--color-danger-link);
  text-decoration: underline;
  text-underline-offset: 2px;
}

.link-btn:disabled {
  opacity: 0.5;
}

.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 9px 16px;
  border: 1px solid var(--color-border-strong);
  border-radius: 9px;
  background: var(--color-bg-card);
  color: var(--color-text-primary);
  font-size: 14px;
  font-weight: 550;
  transition: background-color 0.15s ease, border-color 0.15s ease, opacity 0.15s ease;
}

.btn:hover:not(:disabled) {
  background: var(--color-sage-faint);
  border-color: var(--color-sage-soft);
}

.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.btn:focus-visible {
  outline: 2px solid var(--color-sage-soft);
  outline-offset: 1px;
}

.btn--primary {
  background: var(--color-sage);
  border-color: var(--color-sage);
  color: var(--color-primary-btn-fg);
}

.btn--primary:hover:not(:disabled) {
  background: var(--color-sage-hover);
  border-color: var(--color-sage-hover);
}

.btn--ghost {
  border-color: var(--color-border);
  background: transparent;
}

/* 主题模式三段选择器 */
.segmented {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
  border-radius: 12px;
  background: var(--color-bg-page);
  border: 1px solid var(--color-border);
  max-width: 460px;
}

.segmented__btn {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  padding: 8px 6px;
  border: 1px solid transparent;
  border-radius: 9px;
  background: transparent;
  color: var(--color-text-secondary);
  transition: background-color 0.15s ease, color 0.15s ease, border-color 0.15s ease;
}

.segmented__btn:hover {
  color: var(--color-text-primary);
}

.segmented__btn:focus-visible {
  outline: 2px solid var(--color-sage-soft);
  outline-offset: 1px;
}

.segmented__btn--active {
  background: var(--color-bg-card);
  border-color: var(--color-border-strong);
  color: var(--color-text-primary);
  box-shadow: var(--shadow-card);
}

.segmented__label {
  font-size: 14px;
  font-weight: 650;
}

.segmented__hint {
  font-size: 11px;
  line-height: 1.3;
  color: var(--color-text-secondary);
  text-align: center;
}

/* 轻量开关 */
.switch {
  position: relative;
  flex: none;
  width: 42px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 999px;
  background: var(--color-switch-track);
  transition: background-color 0.16s ease;
}

.switch__knob {
  position: absolute;
  top: 3px;
  left: 3px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--color-switch-knob);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);
  transition: transform 0.16s ease;
}

.switch--on {
  background: var(--color-sage);
}

.switch--on .switch__knob {
  transform: translateX(18px);
}

.switch:focus-visible {
  outline: 2px solid var(--color-sage-soft);
  outline-offset: 2px;
}

.banner {
  margin: 0;
  padding: 11px 14px;
  border-radius: 10px;
  font-size: 13.5px;
  line-height: 1.5;
  word-break: break-word;
}

.banner--error {
  background: var(--color-danger-bg);
  border: 1px solid var(--color-danger-border);
  color: var(--color-danger-fg);
}

.banner--ok {
  background: var(--color-success-bg);
  border: 1px solid var(--color-success-border);
  color: var(--color-success-fg);
}

.settings__actions {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
  padding-top: 2px;
}
</style>
