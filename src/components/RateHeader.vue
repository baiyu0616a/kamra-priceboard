<script setup lang="ts">
import { computed } from "vue";
import { formatBusinessDate } from "../utils/format";

/** 中央标题区：ROOM RATES · TODAY / 今日房价 / 日期（以 PMS 营业日期为准）。 */
const props = defineProps<{
  businessDate: string;
  /** 营业日期是否为本机日期回退值（PMS 营业日期不可得时为 true） */
  dateFallback?: boolean;
}>();

const dateText = computed(() => formatBusinessDate(props.businessDate));
</script>

<template>
  <section class="rate-head">
    <p class="rate-head__eyebrow">ROOM RATES · TODAY</p>
    <h1 class="rate-head__title">今日房价</h1>
    <p class="rate-head__date">
      <span>{{ dateText }}</span>
      <span v-if="dateFallback" class="rate-head__hint" title="PMS 营业日期暂不可得，使用本机日期">
        本机日期
      </span>
    </p>
  </section>
</template>

<style scoped>
.rate-head {
  text-align: center;
  padding: clamp(2px, 0.8vmin, 10px) 0 clamp(4px, 1vmin, 12px);
}

.rate-head__eyebrow {
  margin: 0 0 clamp(6px, 1vmin, 12px);
  font-size: clamp(11px, 1.62vmin, 15px);
  font-weight: 600;
  letter-spacing: 0.3em;
  text-indent: 0.3em;
  color: var(--color-text-secondary);
  text-transform: uppercase;
}

.rate-head__title {
  margin: 0;
  /* 字号再次调大（初版 clamp(26px, 4.1vmin, 40px) → 29/4.6/44 → 现 40/6.4/60），并跟随标题字体设置 */
  font-family: var(--font-display);
  font-size: clamp(40px, 6.4vmin, 60px);
  font-weight: 650;
  letter-spacing: 0.07em;
  text-indent: 0.07em;
  line-height: 1.15;
  color: var(--color-text-primary);
}

.rate-head__date {
  margin: clamp(8px, 1.3vmin, 16px) 0 0;
  font-size: clamp(15.5px, 2.15vmin, 19px);
  color: var(--color-text-secondary);
  letter-spacing: 0.04em;
  font-variant-numeric: tabular-nums;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
}

.rate-head__hint {
  font-size: 11px;
  padding: 1px 8px;
  border-radius: 999px;
  background: var(--color-tight-bg);
  color: var(--color-tight-fg);
}
</style>
