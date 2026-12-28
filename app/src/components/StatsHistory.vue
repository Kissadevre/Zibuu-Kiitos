<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import MetricChart from './MetricChart.vue';
import { formatSize } from '../utils/locale';
import { historyPoints, HISTORY_MS, type StatsPoint } from '../utils/serverStats';
const props = defineProps<{ samples: StatsPoint[]; field: 'cpu' | 'memory' | 'network'; at: number; label: string; unit: string }>();
const { t } = useI18n();
const points = computed(() => historyPoints(props.samples, props.field, props.at));
const enough = computed(() => points.value.filter(p => p[1] !== null).length >= 2);
</script>
<template>
  <div class="stats-history">
    <MetricChart v-if="enough" :points="points" :label="label" :unit="unit" :max="field === 'network' ? undefined : 100" :format="field === 'network' ? formatSize : undefined" :range="[at - HISTORY_MS, at]" />
    <p v-else class="stats-no-history muted">{{ t('system.overview.noHistory') }}</p>
    <small class="muted">{{ t('system.overview.history') }}</small>
  </div>
</template>
