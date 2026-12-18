<script setup lang="ts">
import { onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import DisplayView from "./views/DisplayView.vue";
import SettingsView from "./views/SettingsView.vue";
import ContextMenu from "./components/ContextMenu.vue";
import ConfirmDialog from "./components/ConfirmDialog.vue";
import { useWindowManager } from "./composables/useWindowManager";
import { useRoomRates } from "./composables/useRoomRates";
import { applyTitleFont, useTheme } from "./composables/useTheme";
import { getAutostartEnabled, setAutostartEnabled } from "./services/autostart";
import { isTauriRuntime } from "./services/pms";
import { saveSettings } from "./services/window";
import type { AppSettings, ThemeMode } from "./types/window";

const wm = useWindowManager();
const rates = useRoomRates();
const theme = useTheme();

type ViewName = "display" | "settings";

// 设置加载或变更时，同步主题（模式/坐标）与标题字体到根节点
watch(
  () => rates.state.settings,
  (settings) => {
    theme.applySettings(settings);
    applyTitleFont(previewFont ?? settings.titleFont);
  },
  { deep: true, immediate: true },
);

// 仅浏览器预览（无 Tauri IPC）时支持 ?view=settings / ?menu=1 / ?font=kebao 便于视觉检查
const previewParams =
  typeof window !== "undefined" && !isTauriRuntime()
    ? new URLSearchParams(window.location.search)
    : null;
const previewFont = previewParams?.get("font") === "kebao" ? "kebao" : null;

const view = ref<ViewName>(previewParams?.get("view") === "settings" ? "settings" : "display");

const menu = reactive({
  open: previewParams?.get("menu") === "1",
  x: 64,
  y: 240,
});
const confirmCloseOpen = ref(false);
const autostartEnabled = ref(false);
const autostartBusy = ref(false);

const toast = ref("");
let toastTimer: ReturnType<typeof setTimeout> | null = null;

function showToast(message: string): void {
  toast.value = message;
  if (toastTimer !== null) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toast.value = "";
    toastTimer = null;
  }, 3200);
}

function errorText(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  return "操作失败";
}

// ---------------------------------------------------------------------------
// 右键菜单
// ---------------------------------------------------------------------------

function onContextMenu(event: MouseEvent): void {
  event.preventDefault();
  // 设置页内不弹出价牌管理菜单（保留输入框正常编辑）
  if (view.value !== "display") return;
  menu.x = event.clientX;
  menu.y = event.clientY;
  menu.open = true;
}

function closeMenu(): void {
  menu.open = false;
}

function onMenuRefresh(): void {
  closeMenu();
  void rates.refresh(false);
}

function onMenuReconnect(): void {
  closeMenu();
  void rates.reconnect();
}

async function onMenuToggleAlwaysOnTop(): Promise<void> {
  closeMenu();
  await wm.toggleAlwaysOnTop();
}

async function onMenuToggleFullscreen(): Promise<void> {
  closeMenu();
  await wm.toggleFullscreen();
}

async function onMenuSelectMonitor(index: number): Promise<void> {
  closeMenu();
  await wm.moveToMonitor(index);
}

async function onMenuToggleAutostart(): Promise<void> {
  closeMenu();
  if (autostartBusy.value) return;
  autostartBusy.value = true;
  try {
    autostartEnabled.value = await setAutostartEnabled(!autostartEnabled.value);
    showToast(autostartEnabled.value ? "已开启开机自启动" : "已关闭开机自启动");
  } catch (err) {
    showToast(`切换开机自启动失败：${errorText(err)}`);
  } finally {
    autostartBusy.value = false;
  }
}

function onMenuSettings(): void {
  closeMenu();
  view.value = "settings";
}

/** 右键菜单「外观主题」：手动选择浅色/深色会覆盖自动选择；选「自动」恢复按日出日落切换。 */
async function onMenuSetTheme(mode: ThemeMode): Promise<void> {
  closeMenu();
  const next: AppSettings = { ...rates.state.settings, themeMode: mode };
  if (isTauriRuntime()) {
    try {
      const saved = await saveSettings(next);
      rates.applySettings(saved);
    } catch (err) {
      showToast(`切换外观主题失败：${errorText(err)}`);
      return;
    }
  } else {
    rates.applySettings(next);
  }
  showToast(
    mode === "auto"
      ? "外观主题：自动（按日出日落切换）"
      : mode === "light"
        ? "外观主题：浅色"
        : "外观主题：深色",
  );
}

function onMenuRequestClose(): void {
  closeMenu();
  confirmCloseOpen.value = true;
}

// ---------------------------------------------------------------------------
// 设置页 / 关闭
// ---------------------------------------------------------------------------

function onSettingsBack(): void {
  view.value = "display";
}

async function onSettingsSaved(settings: AppSettings): Promise<void> {
  // 立即按新配置重连 PMS；展示页保持挂载，返回时状态不变
  await rates.onSettingsSaved(settings);
  autostartEnabled.value = await getAutostartEnabled();
}

function onCancelClose(): void {
  confirmCloseOpen.value = false;
}

async function onConfirmClose(): Promise<void> {
  confirmCloseOpen.value = false;
  rates.dispose();
  await wm.quit();
}

onMounted(() => {
  void wm.init();
  void getAutostartEnabled().then((enabled) => {
    autostartEnabled.value = enabled;
  });
});

onBeforeUnmount(() => {
  if (toastTimer !== null) clearTimeout(toastTimer);
  theme.dispose();
  wm.dispose();
});
</script>

<template>
  <div class="app" @contextmenu="onContextMenu">
    <!-- 展示页常驻（设置页覆盖其上），返回时恢复之前的展示状态 -->
    <DisplayView v-show="view === 'display'" />

    <SettingsView v-if="view === 'settings'" @back="onSettingsBack" @saved="onSettingsSaved" />

    <ContextMenu
      v-if="menu.open"
      :x="menu.x"
      :y="menu.y"
      :window-state="wm.state.windowState"
      :monitors="wm.state.monitors"
      :autostart-enabled="autostartEnabled"
      :autostart-busy="autostartBusy"
      :refreshing="rates.state.refreshing"
      :sticky="previewParams?.get('menu') === '1'"
      :theme-mode="theme.state.mode"
      :theme-resolved="theme.state.resolved"
      :sunrise="theme.state.sunrise"
      :sunset="theme.state.sunset"
      @close="closeMenu"
      @refresh="onMenuRefresh"
      @reconnect="onMenuReconnect"
      @toggle-always-on-top="onMenuToggleAlwaysOnTop"
      @toggle-fullscreen="onMenuToggleFullscreen"
      @select-monitor="onMenuSelectMonitor"
      @toggle-autostart="onMenuToggleAutostart"
      @set-theme="onMenuSetTheme"
      @settings="onMenuSettings"
      @request-close="onMenuRequestClose"
    />

    <ConfirmDialog
      :open="confirmCloseOpen"
      title="关闭电子房价牌？"
      message="关闭后将停止房价刷新与展示，直到下次开机自启动或手动启动程序。"
      confirm-text="关闭程序"
      cancel-text="取消"
      @cancel="onCancelClose"
      @confirm="onConfirmClose"
    />

    <Transition name="toast">
      <div v-if="toast" class="toast" role="status">{{ toast }}</div>
    </Transition>
  </div>
</template>

<style scoped>
.app {
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: var(--color-bg-page);
}

.toast {
  position: fixed;
  left: 50%;
  bottom: 28px;
  transform: translateX(-50%);
  z-index: 1500;
  padding: 9px 16px;
  border-radius: 999px;
  background: var(--color-toast-bg);
  color: var(--color-toast-fg);
  font-size: 13px;
  letter-spacing: 0.01em;
  box-shadow: var(--shadow-menu);
  white-space: nowrap;
  max-width: calc(100vw - 32px);
  overflow: hidden;
  text-overflow: ellipsis;
}

.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.2s ease, transform 0.2s ease;
}

.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translate(-50%, 6px);
}
</style>
