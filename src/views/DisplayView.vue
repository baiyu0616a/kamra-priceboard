<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import BrandHeader from "../components/BrandHeader.vue";
import RateHeader from "../components/RateHeader.vue";
import RoomTypeCard from "../components/RoomTypeCard.vue";
import ConnectionStatus from "../components/ConnectionStatus.vue";
import { useRoomRates } from "../composables/useRoomRates";
import type { RoomRate } from "../types/pms";

/**
 * 电子房价牌展示页。
 * 布局核心：房型区占满剩余高度；卡片等分高度并设上限；字号随卡片高度缩放（容器查询单位）；
 * 房型过多、低于最小可读高度时自动分页轮播（不截断、不出现滚动条）。
 */
const rates = useRoomRates();
const { state } = rates;

const GAP_MIN = 8;
const GAP_MAX = 16;
const MIN_CARD_HEIGHT = 88;
const MAX_CARD_HEIGHT = 176;
const PAGE_INTERVAL_MS = 7000;
const MAX_ROOMS_PER_PAGE_FALLBACK = 6;
const MAX_ROOMS_PER_PAGE_LIMIT = 20;

const roomsArea = ref<HTMLElement | null>(null);
const areaH = ref(0);
let resizeObserver: ResizeObserver | null = null;

const snapshot = computed(() => state.snapshot);
const rooms = computed<readonly RoomRate[]>(() => snapshot.value?.rooms ?? []);
const hotelName = computed(() => snapshot.value?.hotel.name?.trim() || "电子房价牌");
const logoDataUrl = computed(() => snapshot.value?.hotel.logoDataUrl ?? null);
const businessDate = computed(() => snapshot.value?.businessDate ?? "");
const dateFallback = computed(
  () => snapshot.value?.businessDateSource === "local" && state.connection === "offline",
);

/** 页脚展示的退房钟点时间（HH:MM，非法/缺失回退 12:00；仅展示，不影响取数） */
const checkoutLabel = computed(() => {
  const raw = String(state.settings.checkoutTime ?? "").trim();
  const m = /^(\d{1,2}):(\d{2})$/.exec(raw);
  if (!m) return "12:00";
  const hour = Number(m[1]);
  const minute = Number(m[2]);
  if (hour > 23 || minute > 59) return "12:00";
  return `${String(hour).padStart(2, "0")}:${m[2]}`;
});

/** 卡片纵向间距：随可用高度轻微变化 */
const gap = computed(() => {
  const h = areaH.value;
  if (h <= 0) return 12;
  return Math.min(GAP_MAX, Math.max(GAP_MIN, h * 0.012));
});

/** 设置页配置的单页最大房型数（默认 6，范围 1–20） */
const configuredMaxRooms = computed(() => {
  const raw = Number(state.settings.maxRoomsPerPage);
  const n = Math.trunc(raw);
  if (!Number.isFinite(n) || n < 1) return MAX_ROOMS_PER_PAGE_FALLBACK;
  return Math.min(n, MAX_ROOMS_PER_PAGE_LIMIT);
});

/** 按屏幕可用高度估算的单页容量（保证卡片不低于最小可读高度；未测量时为无限） */
const heightCapacity = computed(() => {
  const h = areaH.value;
  if (h <= 0) return Number.POSITIVE_INFINITY;
  const g = gap.value;
  return Math.max(1, Math.floor((h + g) / (MIN_CARD_HEIGHT + g)));
});

/** 单页最多显示的卡片数 = min(设置页配置的最大值, 屏幕高度可容纳数) */
const pageSize = computed(() => Math.max(1, Math.min(configuredMaxRooms.value, heightCapacity.value)));

interface RoomPage {
  key: string;
  rooms: RoomRate[];
}

/** 分页：按单页上限顺序装满，超出部分自动翻到下一页（7 个房型、上限 6 → 6 + 1；12 个 → 6 + 6） */
const pages = computed<RoomPage[]>(() => {
  const list = rooms.value as RoomRate[];
  if (list.length === 0) return [];
  const size = pageSize.value;
  const out: RoomPage[] = [];
  for (let i = 0; i < list.length; i += size) {
    out.push({ key: `p${i}`, rooms: list.slice(i, i + size) });
  }
  return out;
});

const pageIndex = ref(0);
const pageCount = computed(() => pages.value.length);
const safePageIndex = computed(() => Math.min(pageIndex.value, Math.max(0, pageCount.value - 1)));
const visibleRooms = computed<readonly RoomRate[]>(
  () => pages.value[safePageIndex.value]?.rooms ?? [],
);

/** 卡片实际高度 → 密度档位（字号由 CSS 容器查询单位进一步自适应） */
const density = computed<"comfortable" | "compact" | "dense">(() => {
  const n = visibleRooms.value.length;
  const h = areaH.value;
  if (n <= 0 || h <= 0) return "comfortable";
  const cardH = Math.min(MAX_CARD_HEIGHT, (h - gap.value * (n - 1)) / n);
  if (cardH >= 132) return "comfortable";
  if (cardH >= 104) return "compact";
  return "dense";
});

const trackStyle = computed(() => ({ "--gap": `${gap.value}px` }));

let pager: ReturnType<typeof setInterval> | null = null;

function stopPager(): void {
  if (pager !== null) {
    clearInterval(pager);
    pager = null;
  }
}

function startPager(): void {
  stopPager();
  if (pageCount.value <= 1) return;
  pager = setInterval(() => {
    const total = pageCount.value;
    if (total > 1) pageIndex.value = (pageIndex.value + 1) % total;
  }, PAGE_INTERVAL_MS);
}

// 房型集合变化（首次加载 / PMS 增删房型）时回到第一页
watch(
  () => rooms.value.map((r) => r.key).join("|"),
  () => {
    pageIndex.value = 0;
  },
);

// 页数变化时重启轮播定时器
watch(pageCount, () => {
  pageIndex.value = Math.min(pageIndex.value, Math.max(0, pageCount.value - 1));
  startPager();
});

watch(
  roomsArea,
  (el) => {
    resizeObserver?.disconnect();
    resizeObserver = null;
    if (!el) {
      areaH.value = 0;
      return;
    }
    areaH.value = el.clientHeight;
    if (typeof ResizeObserver !== "undefined") {
      resizeObserver = new ResizeObserver((entries) => {
        const entry = entries[0];
        if (entry) areaH.value = entry.contentRect.height;
      });
      resizeObserver.observe(el);
    }
  },
  { immediate: true },
);

onMounted(() => {
  void rates.init();
});

onBeforeUnmount(() => {
  stopPager();
  resizeObserver?.disconnect();
  resizeObserver = null;
  rates.dispose();
});
</script>

<template>
  <main class="board" :class="{ 'board--mock': state.mockMode }">
    <header class="board__top">
      <BrandHeader :hotel-name="hotelName" :logo-data-url="logoDataUrl" />
      <ConnectionStatus
        :connection="state.connection"
        :last-success-at="state.lastSuccessAt"
        :refreshing="state.refreshing"
        :last-error="state.lastError"
        :mock-mode="state.mockMode"
      />
    </header>

    <RateHeader :business-date="businessDate" :date-fallback="dateFallback" />

    <!-- 首次加载 -->
    <section v-if="!state.loaded" class="board__state" aria-live="polite">
      <div class="state-card">
        <span class="state-card__spinner" aria-hidden="true"></span>
        <h2 class="state-card__title">正在读取 KamraPMS 房价数据</h2>
        <p class="state-card__desc">首次连接通常只需几秒，请稍候…</p>
      </div>
    </section>

    <!-- 无任何成功数据时的错误态 -->
    <section v-else-if="!snapshot" class="board__state">
      <div class="state-card">
        <h2 class="state-card__title">
          {{ state.connection === "unconfigured" ? "尚未配置 PMS 连接" : "暂时无法连接 KamraPMS" }}
        </h2>
        <p class="state-card__desc">
          {{
            state.connection === "unconfigured"
              ? "请在空白处点击鼠标右键 → 设置，填写 PMS 服务地址与 API 凭据后保存。"
              : state.lastError || "请检查网络与 PMS 服务状态"
          }}
        </p>
        <p class="state-card__hint">
          右键菜单：立即刷新数据 · 重新连接 PMS · 设置。程序会自动重试，无需手动操作。
        </p>
      </div>
    </section>

    <!-- PMS 未返回任何房型 -->
    <section v-else-if="rooms.length === 0" class="board__state">
      <div class="state-card">
        <h2 class="state-card__title">PMS 当前未返回任何房型</h2>
        <p class="state-card__desc">请在 KamraPMS 中确认房型已启用并设置价格，稍后会自动重新读取。</p>
      </div>
    </section>

    <!-- 房型卡片区 -->
    <section v-else ref="roomsArea" class="rooms">
      <div class="rooms__track" :class="{ 'rooms__track--paged': pageCount > 1 }" :style="trackStyle">
        <Transition name="roompage" mode="out-in">
          <div :key="safePageIndex" class="rooms__page">
            <RoomTypeCard
              v-for="room in visibleRooms"
              :key="room.key"
              :room="room"
              :tight-threshold="state.settings.tightThreshold"
              :density="density"
            />
          </div>
        </Transition>
      </div>

      <div v-if="pageCount > 1" class="rooms__dots" aria-hidden="true">
        <span
          v-for="idx in pageCount"
          :key="idx"
          class="rooms__dot"
          :class="{ 'rooms__dot--active': idx - 1 === safePageIndex }"
        ></span>
      </div>
    </section>

    <footer class="board__foot">
      <span>房价与剩余房量由 KamraPMS 提供</span>
      <span class="board__foot-sep" aria-hidden="true">·</span>
      <span>退房时间 {{ checkoutLabel }}</span>
    </footer>
  </main>
</template>

<style scoped>
.board {
  position: relative;
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  padding: var(--page-pad-y) var(--page-pad-x);
  gap: clamp(10px, 1.8vmin, 20px);
  background: var(--color-bg-page);
  overflow: hidden;
}

.board__top {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-height: clamp(60px, 8.4vmin, 84px);
}

/* 房型区：占据剩余高度，绝不滚动 */
.rooms {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.rooms__track {
  flex: 1 1 auto;
  min-height: 0;
  height: 100%;
  overflow: hidden;
}

/* 分页时底部给圆点指示器留出空间，避免贴近最后一张卡片 */
.rooms__track--paged {
  padding-bottom: 16px;
}

.rooms__page {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: var(--gap, 12px);
  height: 100%;
  min-height: 0;
}

.rooms__dots {
  position: absolute;
  left: 0;
  right: 0;
  bottom: clamp(2px, 0.8vmin, 8px);
  display: flex;
  justify-content: center;
  gap: 6px;
  pointer-events: none;
}

.rooms__dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-border-strong);
  transition: background-color 0.25s ease, transform 0.25s ease;
}

.rooms__dot--active {
  background: var(--color-sage-soft);
  transform: scale(1.15);
}

.roompage-enter-active,
.roompage-leave-active {
  transition: opacity 0.22s ease, transform 0.22s ease;
}

.roompage-enter-from {
  opacity: 0;
  transform: translateY(10px);
}

.roompage-leave-to {
  opacity: 0;
  transform: translateY(-8px);
}

/* 空/加载/错误状态 */
.board__state {
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

.state-card {
  max-width: min(520px, 92%);
  background: var(--color-bg-card);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-card);
  padding: clamp(24px, 4vmin, 40px) clamp(22px, 3.4vmin, 36px);
  text-align: center;
}

.state-card__spinner {
  display: inline-block;
  width: 26px;
  height: 26px;
  margin-bottom: 14px;
  border-radius: 50%;
  border: 3px solid var(--color-sage-faint);
  border-top-color: var(--color-sage-soft);
  animation: state-spin 0.9s linear infinite;
}

.state-card__title {
  margin: 0;
  font-size: clamp(18px, 2.4vmin, 22px);
  font-weight: 650;
  letter-spacing: 0.02em;
}

.state-card__desc {
  margin: 10px 0 0;
  font-size: clamp(13px, 1.7vmin, 15px);
  line-height: 1.65;
  color: var(--color-text-secondary);
  word-break: break-word;
}

.state-card__hint {
  margin: 14px 0 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--color-text-secondary);
  opacity: 0.85;
}

@keyframes state-spin {
  to {
    transform: rotate(360deg);
  }
}

.board__foot {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 4px 8px;
  text-align: center;
  font-size: clamp(11.5px, 1.5vmin, 13px);
  letter-spacing: 0.06em;
  color: var(--color-text-secondary);
  padding-top: clamp(2px, 0.6vmin, 6px);
  font-variant-numeric: tabular-nums;
}

.board__foot-sep {
  opacity: 0.55;
}
</style>
