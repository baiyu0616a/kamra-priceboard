<script setup lang="ts">
import { computed } from "vue";
import { formatClock } from "../utils/format";

/** 连接状态与最后更新时间（品牌行右侧）。 */
const props = defineProps<{
  connection: "connecting" | "online" | "offline" | "unconfigured";
  lastSuccessAt: number | null;
  refreshing: boolean;
  lastError: string;
  mockMode: boolean;
}>();

const lastUpdated = computed(() =>
  props.lastSuccessAt !== null ? formatClock(props.lastSuccessAt) : null,
);

const offlineLabel = computed(() => {
  if (lastUpdated.value) return `连接异常 · 数据为 ${lastUpdated.value} 缓存`;
  return "连接异常 · 尚无数据";
});
</script>

<template>
  <div class="conn" :title="lastError || undefined">
    <span v-if="mockMode" class="conn__pill conn__pill--mock">MOCK 数据 · 非实时</span>
    <template v-else>
      <span v-if="connection === 'online'" class="conn__ok">
        <i class="conn__dot" aria-hidden="true"></i>
        <span>最后更新 {{ lastUpdated ?? "—" }}</span>
        <span v-if="refreshing" class="conn__refreshing">· 刷新中</span>
      </span>
      <span v-else-if="connection === 'offline'" class="conn__pill conn__pill--warn">
        {{ offlineLabel }}
      </span>
      <span v-else-if="connection === 'unconfigured'" class="conn__pill conn__pill--muted">
        未配置 API 凭据 · 右键进入设置
      </span>
      <span v-else class="conn__ok conn__ok--muted">
        <i class="conn__dot conn__dot--pulse" aria-hidden="true"></i>
        <span>正在连接 KamraPMS…</span>
      </span>
    </template>
  </div>
</template>

<style scoped>
.conn {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  min-height: 28px;
  font-size: clamp(11.5px, 1.55vmin, 13.5px);
  color: var(--color-text-secondary);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.conn__ok {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.conn__ok--muted {
  color: var(--color-text-secondary);
}

.conn__dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--color-sage-soft);
  flex: none;
}

.conn__dot--pulse {
  background: var(--color-text-secondary);
  animation: conn-pulse 1.6s ease-in-out infinite;
}

.conn__refreshing {
  color: var(--color-text-secondary);
  opacity: 0.8;
}

.conn__pill {
  display: inline-flex;
  align-items: center;
  padding: 4px 10px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.01em;
}

.conn__pill--warn {
  background: var(--color-tight-bg);
  color: var(--color-tight-fg);
}

.conn__pill--muted {
  background: var(--color-soldout-bg);
  color: var(--color-soldout-fg);
}

.conn__pill--mock {
  background: var(--color-tight-bg);
  color: var(--color-tight-fg);
  border: 1px dashed var(--color-mock-border);
}

@keyframes conn-pulse {
  0%,
  100% {
    opacity: 0.35;
  }
  50% {
    opacity: 1;
  }
}
</style>
