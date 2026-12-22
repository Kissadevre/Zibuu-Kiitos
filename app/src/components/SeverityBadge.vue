<script setup lang="ts">
import { TriangleAlert, Info } from 'lucide-vue-next';
import { useI18n } from 'vue-i18n';
defineProps<{
    severity: number;
}>();
const { t } = useI18n();
</script>
<template>
  <span class="severity-badge" :class="`severity-${severity}`">
    <TriangleAlert v-if="severity > 1" :size="14" />
    <Info v-else :size="14" />
    {{ t(`zabbix.severity${severity}`) }}
  </span>
</template>
