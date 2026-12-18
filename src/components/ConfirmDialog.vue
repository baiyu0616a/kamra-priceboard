<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, watch } from "vue";

/** 简洁确认弹窗（关闭程序前防误触）。 */
const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    message: string;
    confirmText?: string;
    cancelText?: string;
  }>(),
  { confirmText: "确认", cancelText: "取消" },
);

const emit = defineEmits<{
  (e: "confirm"): void;
  (e: "cancel"): void;
}>();

const cancelBtn = ref<HTMLButtonElement | null>(null);

function onKeyDown(event: KeyboardEvent): void {
  if (!props.open) return;
  if (event.key === "Escape") {
    event.preventDefault();
    emit("cancel");
  }
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      document.addEventListener("keydown", onKeyDown, true);
      void nextTick(() => cancelBtn.value?.focus());
    } else {
      document.removeEventListener("keydown", onKeyDown, true);
    }
  },
);

onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKeyDown, true);
});
</script>

<template>
  <Teleport to="body">
    <Transition name="dialog">
      <div
        v-if="open"
        class="dialog"
        role="dialog"
        aria-modal="true"
        :aria-label="title"
        @click.self="emit('cancel')"
      >
        <div class="dialog__card">
          <h2 class="dialog__title">{{ title }}</h2>
          <p class="dialog__msg">{{ message }}</p>
          <div class="dialog__actions">
            <button ref="cancelBtn" type="button" class="dialog__btn" @click="emit('cancel')">
              {{ cancelText }}
            </button>
            <button type="button" class="dialog__btn dialog__btn--danger" @click="emit('confirm')">
              {{ confirmText }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.dialog {
  position: fixed;
  inset: 0;
  z-index: 2000;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: var(--color-overlay);
  backdrop-filter: blur(2px);
}

.dialog__card {
  width: min(400px, 100%);
  background: var(--color-bg-elevated);
  border: 1px solid var(--color-border);
  border-radius: 18px;
  box-shadow: var(--shadow-menu);
  padding: 24px 24px 20px;
  text-align: left;
}

.dialog__title {
  margin: 0;
  font-size: 18px;
  font-weight: 650;
  letter-spacing: 0.01em;
}

.dialog__msg {
  margin: 10px 0 0;
  font-size: 14px;
  line-height: 1.65;
  color: var(--color-text-secondary);
  word-break: break-word;
}

.dialog__actions {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 22px;
}

.dialog__btn {
  min-width: 88px;
  padding: 9px 16px;
  border-radius: 9px;
  border: 1px solid var(--color-border-strong);
  background: var(--color-bg-card);
  color: var(--color-text-primary);
  font-size: 14px;
  font-weight: 550;
  transition: background-color 0.12s ease, border-color 0.12s ease;
}

.dialog__btn:hover {
  background: var(--color-hover-bg);
}

.dialog__btn:focus-visible {
  outline: 2px solid var(--color-sage-soft);
  outline-offset: 1px;
}

.dialog__btn--danger {
  border-color: var(--color-solid-danger-border);
  background: var(--color-solid-danger-bg);
  color: #fff;
}

.dialog__btn--danger:hover {
  background: var(--color-solid-danger-bg-hover);
  border-color: var(--color-solid-danger-bg);
}

.dialog-enter-active,
.dialog-leave-active {
  transition: opacity 0.16s ease;
}

.dialog-enter-active .dialog__card,
.dialog-leave-active .dialog__card {
  transition: transform 0.16s ease;
}

.dialog-enter-from,
.dialog-leave-to {
  opacity: 0;
}

.dialog-enter-from .dialog__card,
.dialog-leave-to .dialog__card {
  transform: translateY(6px) scale(0.985);
}
</style>
