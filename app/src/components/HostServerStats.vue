<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { RefreshCw } from 'lucide-vue-next';
import { isBackendError, type ServerStats } from '../api';
import { useWorkspace } from '../stores/workspace';
import { useSystem } from '../stores/system';
import { useServerStats } from '../stores/serverStats';
import { finite, memoryPercent, diskSeverity } from '../utils/serverStats';
import { formatPercentage, formatDateTime } from '../utils/locale';
import UiButton from './UiButton.vue';
const props = defineProps<{ hostId: string }>(), { t } = useI18n(), workspace = useWorkspace(), system = useSystem(), stats = useServerStats();
const data = ref<ServerStats | null>(), error = ref(''), detail = ref(''), loading = ref(false), at = ref<number>();
let generation = 0, disposed = false;
const fullest = computed(() => data.value?.disks.filter(d => finite(d.percent)).reduce<ServerStats['disks'][number] | undefined>((max, disk) => !max || disk.percent > max.percent ? disk : max, undefined));
const percent = (value: unknown) => finite(value) ? formatPercentage(value) : t('system.overview.unavailable');
async function refresh() {
  if (loading.value) return;
  const host = props.hostId, ticket = ++generation;
  const valid = () => !disposed && ticket === generation && props.hostId === host && workspace.vault.unlocked && workspace.isEnabled('system');
  if (!valid()) return;
  loading.value = true; error.value = ''; detail.value = '';
  try { const result = await stats.read(host, true, valid); if (valid() && result !== undefined) { data.value = result; at.value = result ? Date.now() : undefined; } }
  catch (e) { if (valid()) { error.value = isBackendError(e) ? e.code : 'stats_failed'; detail.value = isBackendError(e) ? e.detail : String(e); } }
  finally { if (valid()) loading.value = false; }
}
function open() { system.hostId = props.hostId; system.tab = 'overview'; workspace.go('system'); }
watch(() => [props.hostId, workspace.vault.unlocked, workspace.isEnabled('system')], () => { generation++; loading.value = false; data.value = undefined; at.value = undefined; void refresh(); }, { immediate: true, flush: 'sync' });
onBeforeUnmount(() => { disposed = true; generation++; });
</script>
<template>
  <section class="detail-section host-server-stats" :aria-label="t('system.overview.title')" :aria-busy="loading">
    <header class="section-heading"><h3>{{ t('system.overview.title') }}</h3><UiButton icon-only :label="t('system.overview.refresh')" :loading="loading" @click="refresh"><RefreshCw :size="16" /></UiButton></header>
    <div v-if="error" class="callout warning" role="alert"><p>{{ error === 'stats_unsupported' ? t('system.overview.unsupported', { system: detail || t('system.overview.unavailable') }) : t(`errors.${error}`) }}</p><pre v-if="detail && error !== 'stats_unsupported'" class="system-status">{{ detail }}</pre></div>
    <template v-if="data"><dl class="stats-facts" :class="{ 'stats-stale': error }"><div><dt>{{ t('system.overview.cpu') }}</dt><dd>{{ percent(data.cpu_percent) }}</dd></div><div><dt>{{ t('system.overview.memory') }}</dt><dd>{{ percent(memoryPercent(data)) }}</dd></div><div><dt>{{ t('system.overview.fullestDisk') }}</dt><dd :class="fullest ? `${diskSeverity(fullest.percent, fullest.inodes_percent)}-text` : ''">{{ fullest ? `${fullest.mount} · ${percent(fullest.percent)}` : t('system.overview.unavailable') }}</dd></div></dl><small v-if="at" class="muted">{{ t('system.overview.updated', { time: formatDateTime(at, { hour: '2-digit', minute: '2-digit', second: '2-digit' }) }) }}</small></template>
    <p v-else-if="loading" role="status" class="muted">{{ t('app.loading') }}</p>
    <p v-else-if="!error" class="muted">{{ t('system.overview.connect') }}</p>
    <UiButton :label="t('system.overview.full')" @click="open" />
  </section>
</template>
