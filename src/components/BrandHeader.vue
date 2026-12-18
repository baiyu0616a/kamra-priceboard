<script setup lang="ts">
import { ref, watch } from "vue";

/** 顶部品牌区：酒店 LOGO + 酒店名称（均由 KamraPMS 动态获取）。 */
const props = defineProps<{
  hotelName: string;
  logoDataUrl: string | null;
}>();

const logoFailed = ref(false);
watch(
  () => props.logoDataUrl,
  () => {
    logoFailed.value = false;
  },
);
</script>

<template>
  <header class="brand">
    <div class="brand__logo" aria-hidden="true">
      <img
        v-if="logoDataUrl && !logoFailed"
        class="brand__img"
        :src="logoDataUrl"
        alt=""
        draggable="false"
        @error="logoFailed = true"
      />
      <!-- 无 LOGO 或加载失败时的简洁默认占位图形 -->
      <svg v-else class="brand__mark" viewBox="0 0 40 40" role="img" aria-label="默认标识">
        <rect width="40" height="40" rx="10" fill="var(--color-sage)" />
        <rect x="10" y="12" width="20" height="3.2" rx="1.6" fill="var(--color-bg-page)" />
        <rect x="10" y="18.4" width="13" height="3.2" rx="1.6" fill="var(--color-bg-page)" />
        <rect x="10" y="24.8" width="16.5" height="3.2" rx="1.6" fill="var(--color-bg-page)" />
      </svg>
    </div>
    <div class="brand__text">
      <span class="brand__name">{{ hotelName }}</span>
    </div>
  </header>
</template>

<style scoped>
.brand {
  display: flex;
  align-items: center;
  gap: clamp(12px, 2vmin, 18px);
  min-width: 0;
}

.brand__logo {
  flex: none;
  width: clamp(60px, 8.4vmin, 84px);
  height: clamp(60px, 8.4vmin, 84px);
  border-radius: 16px;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--color-bg-card);
  box-shadow: 0 0 0 1px var(--color-border);
}

.brand__img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
}

.brand__mark {
  width: 100%;
  height: 100%;
  display: block;
}

.brand__text {
  min-width: 0;
}

.brand__name {
  display: block;
  /* 字号再次调大（初版 clamp(16px, 2.3vmin, 20px) → 20/3.1/27 → 现 28/4.6/42） */
  font-family: var(--font-display);
  font-size: clamp(28px, 4.6vmin, 42px);
  font-weight: 650;
  line-height: 1.2;
  letter-spacing: 0.02em;
  color: var(--color-text-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 50vw;
}
</style>
