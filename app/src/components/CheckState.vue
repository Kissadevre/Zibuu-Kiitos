<script setup lang="ts">
import { CircleCheck, CircleX, TriangleAlert, Pause, LoaderCircle, Minus, Check, X } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
defineProps<{
    status: string;
}>();
const { t } = useI18n();
const icons: Record<string, typeof Minus> = { up: CircleCheck, down: CircleX, degraded: TriangleAlert, paused: Pause, pending: LoaderCircle, running: LoaderCircle, queued: Minus, done: CircleCheck, ok: Check, failed: CircleX, cancelled: X, missed: Minus };
</script>
<template>
  <span class="check-state" :class="`state-${status}`">
    <component :is="icons[status] || Minus" :size="15" />
    {{ t(`states.${status in icons ? status : 'unknown'}`) }}
  </span>
</template>
