<script setup lang="ts">
import { computed } from "vue";
import type { RoomRate, StockLevel } from "../types/pms";
import { formatPriceParts, stockLabel, stockLevel } from "../utils/format";

/**
 * 房型卡片：左（房型名称）右（库存状态 + 今日价格）两栏。
 * 右侧列宽按卡片宽度比例固定（minmax(172px, 34%)），价格始终右对齐，
 * 不随房型名称长度或价格位数变化而漂移；卡片内字号使用容器查询单位随卡片高度自适应。
 */
const props = defineProps<{
  room: RoomRate;
  tightThreshold: number;
  density: "comfortable" | "compact" | "dense";
}>();

const level = computed<StockLevel>(() => stockLevel(props.room.available, props.tightThreshold));
const label = computed(() => stockLabel(level.value, props.room.available));
const parts = computed(() => {
  if (props.room.price === null) return null;
  return formatPriceParts(props.room.price, props.room.currency || "CNY");
});
const priceTitle = computed(() => props.room.priceError ?? undefined);
const ariaLabel = computed(() => {
  const priceText = parts.value ? `，${parts.value.symbol}${parts.value.amount}` : "，报价暂不可用";
  return `${props.room.name}，${label.value}${priceText}`;
});
</script>

<template>
  <article
    class="room"
    :class="[`room--${level}`, `room--${density}`]"
    :aria-label="ariaLabel"
  >
    <span class="room__bar" aria-hidden="true"></span>
    <div class="room__inner">
      <div class="room__main">
        <h3 class="room__name" :title="room.name">{{ room.name }}</h3>
      </div>
      <div class="room__side">
        <span class="room__pill">
          <i class="room__dot" aria-hidden="true"></i>
          <span>{{ label }}</span>
        </span>
        <div v-if="parts" class="room__price">
          <span class="room__symbol">{{ parts.symbol }}</span>
          <span class="room__amount">{{ parts.amount }}</span>
          <span class="room__unit">/ 晚</span>
        </div>
        <div v-else class="room__price room__price--na" :title="priceTitle">
          <span class="room__amount">—</span>
        </div>
      </div>
    </div>
  </article>
</template>

<style scoped>
.room {
  position: relative;
  flex: 1 1 0;
  min-height: 0;
  max-height: var(--card-max, 176px);
  background: var(--color-bg-card);
  border: 1px solid var(--color-border);
  border-radius: 16px;
  box-shadow: var(--shadow-card);
  overflow: hidden;
  /* 让卡片内部元素可使用 cqh / cqw 随卡片实际高度缩放 */
  container-type: size;
}

.room__bar {
  position: absolute;
  left: 0;
  top: clamp(10px, 14cqh, 22px);
  bottom: clamp(10px, 14cqh, 22px);
  width: 4px;
  border-radius: 0 3px 3px 0;
  background: var(--color-bar-ok);
}

.room--tight .room__bar {
  background: var(--color-bar-tight);
}

.room--soldout .room__bar {
  background: var(--color-bar-soldout);
}

.room__inner {
  height: 100%;
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(172px, 34%);
  align-items: center;
  column-gap: clamp(10px, 2cqw, 24px);
  padding: clamp(8px, 11cqh, 24px) clamp(14px, 2.6cqw, 30px) clamp(8px, 11cqh, 24px)
    clamp(18px, 3cqw, 32px);
}

.room__main {
  min-width: 0;
  display: flex;
  align-items: center;
}

.room__name {
  margin: 0;
  font-size: clamp(17px, 23.5cqh, 30px);
  font-weight: 650;
  line-height: 1.22;
  letter-spacing: 0.015em;
  color: var(--color-text-primary);
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  overflow: hidden;
  overflow-wrap: anywhere;
}

.room__side {
  align-self: stretch;
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  justify-content: space-between;
  gap: clamp(2px, 1.2cqh, 8px);
  padding: clamp(2px, 2cqh, 6px) 0;
  text-align: right;
  min-height: 0;
}

.room__pill {
  display: inline-flex;
  align-items: center;
  gap: 0.45em;
  max-width: 100%;
  padding: clamp(2px, 4.2cqh, 6px) clamp(8px, 1.2cqw, 13px);
  border-radius: 999px;
  font-size: clamp(11px, 12.2cqh, 14px);
  font-weight: 600;
  line-height: 1.25;
  white-space: nowrap;
  background: var(--color-ok-bg);
  color: var(--color-ok-fg);
}

.room__dot {
  width: 0.42em;
  height: 0.42em;
  border-radius: 50%;
  background: currentColor;
  flex: none;
}

.room--tight .room__pill {
  background: var(--color-tight-bg);
  color: var(--color-tight-fg);
}

.room--soldout .room__pill {
  background: var(--color-soldout-bg);
  color: var(--color-soldout-fg);
}

.room__price {
  display: flex;
  align-items: baseline;
  justify-content: flex-end;
  white-space: nowrap;
  color: var(--color-text-price);
  font-family: var(--font-numeric);
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

.room__symbol {
  font-size: clamp(15px, 20cqh, 26px);
  font-weight: 650;
  margin-right: 2px;
  transform: translateY(-0.08em);
}

.room__amount {
  font-size: clamp(26px, 38cqh, 52px);
  font-weight: 700;
  letter-spacing: -0.01em;
}

.room__unit {
  font-family: var(--font-sans);
  font-size: clamp(11px, 12cqh, 14px);
  font-weight: 500;
  color: var(--color-text-secondary);
  margin-left: 5px;
  letter-spacing: 0.02em;
}

.room__price--na .room__amount {
  color: var(--color-text-secondary);
}

/* 售罄：中性灰处理，仍保留房型名称与价格 */
.room--soldout {
  background: var(--color-card-soldout-bg);
  border-color: var(--color-card-soldout-border);
  box-shadow: none;
}

.room--soldout .room__name {
  color: var(--color-card-soldout-text);
}

.room--soldout .room__price {
  color: var(--color-card-soldout-price);
}

/* 更紧凑的密度：略微收紧内边距与状态标识 */
.room--dense .room__inner {
  padding-top: clamp(6px, 9cqh, 16px);
  padding-bottom: clamp(6px, 9cqh, 16px);
}
</style>
