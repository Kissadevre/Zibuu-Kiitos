<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { CheckResultRow } from '../bindings';
import { recentSlots } from '../utils/operations';
const props = defineProps<{
    rows: CheckResultRow[];
    interval: number;
}>(), { t } = useI18n();
const slots = computed(() => recentSlots(props.rows, props.interval));
</script>
<template>
  <div class="uptime-bar" :aria-label="t('monitoring.recent')" role="img">
    <span v-for="(state,i) in slots" :key="i" :class="`bar-${state}`" :title="t(`states.${state}`)" />
  </div>
</template>
