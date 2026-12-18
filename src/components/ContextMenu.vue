<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { MonitorInfo, WindowState } from "../types/window";

/**
 * 自定义右键管理菜单（替代浏览器默认菜单；纯 DOM 覆盖层，全屏模式下同样可用）。
 * 菜单文字随窗口状态动态更新；"切换显示器"为内嵌二级列表。
 */
const props = defineProps<{
  x: number;
  y: number;
  windowState: WindowState | null;
  monitors: readonly MonitorInfo[];
  autostartEnabled: boolean;
  autostartBusy: boolean;
  refreshing: boolean;
  /** 仅离线预览使用：禁用失焦自动关闭，便于截图检查 */
  sticky?: boolean;
  themeMode: "auto" | "light" | "dark";
  themeResolved: "light" | "dark";
  sunrise: string | null;
  sunset: string | null;
}>();

const emit = defineEmits<{
  (e: "close"): void;
  (e: "refresh"): void;
  (e: "reconnect"): void;
  (e: "toggleAlwaysOnTop"): void;
  (e: "toggleFullscreen"): void;
  (e: "selectMonitor", index: number): void;
  (e: "toggleAutostart"): void;
  (e: "setTheme", mode: "auto" | "light" | "dark"): void;
  (e: "settings"): void;
  (e: "requestClose"): void;
}>();

const VIEW_MARGIN = 8;

const menuEl = ref<HTMLElement | null>(null);
const pos = ref({ left: "0px", top: "0px" });
const view = ref<"root" | "monitors" | "theme">("root");

const themeLabel = computed(() => {
  if (props.themeMode === "light") return "浅色";
  if (props.themeMode === "dark") return "深色";
  return props.themeResolved === "dark" ? "自动 · 夜间" : "自动 · 白天";
});

const autoDetail = computed(() => {
  if (props.sunrise && props.sunset) return `日出 ${props.sunrise} · 日落 ${props.sunset}`;
  return "按日出/日落自动切换";
});

const targetLabel = computed(() => {
  const count = props.monitors.length;
  const target = props.windowState?.targetIndex;
  if (typeof target !== "number") return count > 1 ? "选择" : "1 台";
  return `第 ${target + 1} 台`;
});

/** 依据菜单实际尺寸把位置钳制在可视区域内（不会被窗口边界裁掉）。 */
async function place(): Promise<void> {
  await nextTick();
  const el = menuEl.value;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const w = el?.offsetWidth ?? 240;
  const h = el?.offsetHeight ?? 320;
  const left = Math.max(VIEW_MARGIN, Math.min(props.x, vw - w - VIEW_MARGIN));
  const top = Math.max(VIEW_MARGIN, Math.min(props.y, vh - h - VIEW_MARGIN));
  pos.value = { left: `${left}px`, top: `${top}px` };
}

/** 在菜单外点击或按下其他鼠标键时关闭。 */
function onDocPointerDown(event: PointerEvent): void {
  const el = menuEl.value;
  if (!el) return;
  if (event.target instanceof Node && el.contains(event.target)) return;
  emit("close");
}

function onDocKeyDown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    emit("close");
  }
}

function onWindowBlur(): void {
  emit("close");
}

watch(
  () => [props.x, props.y, view.value],
  () => {
    void place();
  },
);

onMounted(() => {
  void place();
  document.addEventListener("pointerdown", onDocPointerDown, true);
  document.addEventListener("keydown", onDocKeyDown, true);
  if (!props.sticky) {
    window.addEventListener("blur", onWindowBlur);
    window.addEventListener("resize", onWindowBlur);
  }
});

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onDocPointerDown, true);
  document.removeEventListener("keydown", onDocKeyDown, true);
  window.removeEventListener("blur", onWindowBlur);
  window.removeEventListener("resize", onWindowBlur);
});
</script>

<template>
  <div
    ref="menuEl"
    class="ctx"
    :style="pos"
    role="menu"
    aria-label="管理菜单"
    @contextmenu.prevent.stop
    @pointerdown.stop
  >
    <template v-if="view === 'root'">
      <button
        type="button"
        class="ctx__item"
        role="menuitem"
        :disabled="refreshing"
        @click="emit('refresh')"
      >
        <span>立即刷新数据</span>
        <span v-if="refreshing" class="ctx__meta">刷新中…</span>
      </button>
      <button type="button" class="ctx__item" role="menuitem" @click="emit('reconnect')">
        <span>重新连接 PMS</span>
      </button>

      <div class="ctx__sep" role="separator"></div>

      <button type="button" class="ctx__item" role="menuitem" @click="emit('toggleAlwaysOnTop')">
        <span>{{ windowState?.alwaysOnTop ? "取消窗口置顶" : "恢复窗口置顶" }}</span>
        <span class="ctx__meta">{{ windowState?.alwaysOnTop ? "当前：置顶" : "当前：未置顶" }}</span>
      </button>
      <button type="button" class="ctx__item" role="menuitem" @click="emit('toggleFullscreen')">
        <span>{{ windowState?.fullscreen ? "退出全屏" : "恢复全屏" }}</span>
        <span class="ctx__meta">{{ windowState?.fullscreen ? "当前：全屏" : "当前：窗口" }}</span>
      </button>
      <button
        type="button"
        class="ctx__item"
        role="menuitem"
        aria-haspopup="true"
        @click="view = 'monitors'"
      >
        <span>切换显示器</span>
        <span class="ctx__meta">{{ targetLabel }} ›</span>
      </button>
      <button
        type="button"
        class="ctx__item"
        role="menuitem"
        aria-haspopup="true"
        @click="view = 'theme'"
      >
        <span>外观主题</span>
        <span class="ctx__meta">{{ themeLabel }} ›</span>
      </button>
      <button
        type="button"
        class="ctx__item"
        role="menuitemcheckbox"
        :aria-checked="autostartEnabled"
        :disabled="autostartBusy"
        @click="emit('toggleAutostart')"
      >
        <span>开机自启动</span>
        <span class="ctx__switch" :class="{ 'ctx__switch--on': autostartEnabled }">
          <i class="ctx__switch-knob"></i>
        </span>
      </button>

      <div class="ctx__sep" role="separator"></div>

      <button type="button" class="ctx__item" role="menuitem" @click="emit('settings')">
        <span>设置</span>
      </button>

      <div class="ctx__sep" role="separator"></div>

      <button
        type="button"
        class="ctx__item ctx__item--danger"
        role="menuitem"
        @click="emit('requestClose')"
      >
        <span>关闭程序</span>
      </button>
    </template>

    <template v-else-if="view === 'monitors'">
      <div class="ctx__head">切换显示器（{{ monitors.length }} 台）</div>
      <button
        v-for="m in monitors"
        :key="m.index"
        type="button"
        class="ctx__item ctx__item--monitor"
        role="menuitemradio"
        :aria-checked="windowState?.targetIndex === m.index"
        :disabled="windowState?.targetIndex === m.index"
        @click="emit('selectMonitor', m.index)"
      >
        <span class="ctx__mon-name">第 {{ m.index + 1 }} 台 · {{ m.name ?? "显示器" }}</span>
        <span class="ctx__meta">
          {{ m.width }}×{{ m.height }}{{ m.isPrimary ? " · 主屏" : ""
          }}{{ windowState?.targetIndex === m.index ? " · 当前" : "" }}
        </span>
      </button>
      <div class="ctx__sep" role="separator"></div>
      <button type="button" class="ctx__item" role="menuitem" @click="view = 'root'">
        <span>‹ 返回</span>
      </button>
    </template>

    <template v-else>
      <div class="ctx__head">外观主题</div>
      <button
        type="button"
        class="ctx__item ctx__item--option"
        role="menuitemradio"
        :aria-checked="themeMode === 'auto'"
        :disabled="themeMode === 'auto'"
        @click="emit('setTheme', 'auto')"
      >
        <span class="ctx__mon-name">自动（日出 / 日落）</span>
        <span class="ctx__meta">{{ autoDetail }}{{ themeMode === "auto" ? " · 当前" : "" }}</span>
      </button>
      <button
        type="button"
        class="ctx__item ctx__item--option"
        role="menuitemradio"
        :aria-checked="themeMode === 'light'"
        :disabled="themeMode === 'light'"
        @click="emit('setTheme', 'light')"
      >
        <span class="ctx__mon-name">浅色（暖白）</span>
        <span class="ctx__meta">{{ themeMode === "light" ? "当前" : "手动覆盖自动" }}</span>
      </button>
      <button
        type="button"
        class="ctx__item ctx__item--option"
        role="menuitemradio"
        :aria-checked="themeMode === 'dark'"
        :disabled="themeMode === 'dark'"
        @click="emit('setTheme', 'dark')"
      >
        <span class="ctx__mon-name">深色（夜间）</span>
        <span class="ctx__meta">{{ themeMode === "dark" ? "当前" : "手动覆盖自动" }}</span>
      </button>
      <div class="ctx__sep" role="separator"></div>
      <button type="button" class="ctx__item" role="menuitem" @click="view = 'root'">
        <span>‹ 返回</span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.ctx {
  position: fixed;
  z-index: 1000;
  min-width: 228px;
  max-width: min(340px, calc(100vw - 16px));
  max-height: calc(100vh - 16px);
  overflow-y: auto;
  scrollbar-width: none;
  padding: 6px;
  background: var(--color-bg-elevated);
  border: 1px solid var(--color-border);
  border-radius: 14px;
  box-shadow: var(--shadow-menu);
  color: var(--color-text-primary);
  font-size: 14px;
  line-height: 1.3;
  user-select: none;
}

.ctx::-webkit-scrollbar {
  display: none;
}

.ctx__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  width: 100%;
  padding: 9px 12px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  text-align: left;
  font-size: 14px;
  font-weight: 500;
  color: var(--color-text-primary);
  transition: background-color 0.12s ease;
}

.ctx__item:hover:not(:disabled),
.ctx__item:focus-visible {
  background: var(--color-hover-bg);
  outline: none;
}

.ctx__item:disabled {
  color: var(--color-text-secondary);
  cursor: default;
  opacity: 0.7;
}

.ctx__item--danger {
  color: var(--color-danger);
}

.ctx__item--danger:hover:not(:disabled) {
  background: var(--color-danger-bg);
}

.ctx__meta {
  font-size: 12px;
  font-weight: 400;
  color: var(--color-text-secondary);
  white-space: nowrap;
  flex: none;
}

.ctx__item--monitor,
.ctx__item--option {
  flex-direction: column;
  align-items: flex-start;
  gap: 3px;
  padding: 9px 12px;
}

.ctx__mon-name {
  font-size: 14px;
  font-weight: 550;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ctx__head {
  padding: 7px 12px 5px;
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.04em;
  color: var(--color-text-secondary);
}

.ctx__sep {
  height: 1px;
  margin: 5px 6px;
  background: var(--color-border);
}

/* 开机自启动：轻量开关指示 */
.ctx__switch {
  position: relative;
  flex: none;
  width: 30px;
  height: 17px;
  border-radius: 999px;
  background: var(--color-switch-track);
  transition: background-color 0.15s ease;
}

.ctx__switch-knob {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 13px;
  height: 13px;
  border-radius: 50%;
  background: var(--color-switch-knob);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.18);
  transition: transform 0.15s ease;
}

.ctx__switch--on {
  background: var(--color-sage);
}

.ctx__switch--on .ctx__switch-knob {
  transform: translateX(13px);
}
</style>
