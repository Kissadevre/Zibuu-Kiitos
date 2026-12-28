<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { RefreshCw, Pause, Play, TriangleAlert } from 'lucide-vue-next';
import { useServerOverview } from '../composables/useServerOverview';
import { useWorkspace } from '../stores/workspace';
import { useSystem } from '../stores/system';
import { finite, memoryUsed, memoryPercent, diskSeverity } from '../utils/serverStats';
import { formatDateTime, formatNumber, formatPercentage, formatSize } from '../utils/locale';
import UiButton from './UiButton.vue';
import EmptyState from './EmptyState.vue';
import StatsHistory from './StatsHistory.vue';
const { t } = useI18n(), workspace = useWorkspace(), system = useSystem();
const { entry, paused, loading, interval, refresh } = useServerOverview();
const data = computed(() => entry.value?.data), sort = ref<'cpu' | 'memory'>('cpu'), saving = ref(false);
const processes = computed(() => sort.value === 'cpu' ? data.value?.top_cpu : data.value?.top_memory);
const na = () => t('system.overview.unavailable');
const text = (value: string | null | undefined) => value?.trim() || na();
const percent = (value: unknown) => finite(value) ? formatPercentage(value) : na();
const size = (value: unknown) => finite(value) ? formatSize(value) : na();
const number = (value: unknown) => finite(value) ? formatNumber(value, { maximumFractionDigits: 2 }) : na();
function uptime(value: unknown) {
  if (!finite(value)) return na();
  const days = Math.floor(value / 86400), hours = Math.floor(value % 86400 / 3600), minutes = Math.floor(value % 3600 / 60);
  return [days ? t('system.overview.days', { count: formatNumber(days) }, days) : '', hours ? t('system.overview.hours', { count: formatNumber(hours) }, hours) : '', !days || minutes ? t('system.overview.minutes', { count: formatNumber(minutes) }, minutes) : ''].filter(Boolean).join(', ');
}
async function saveInterval(event: Event) {
  if (!workspace.settings) return;
  saving.value = true;
  try { await workspace.saveSettings({ ...workspace.settings, stats_interval_secs: Number((event.target as HTMLElement & { value: string }).value) }); }
  catch (e) { workspace.error(e); }
  finally { saving.value = false; }
}
</script>
<template>
  <section class="server-overview" :aria-label="t('system.overview.title')" :aria-busy="loading">
    <div class="stats-controls">
      <p class="muted stats-updated" role="status">{{ entry?.at ? t('system.overview.updated', { time: formatDateTime(entry.at, { hour: '2-digit', minute: '2-digit', second: '2-digit' }) }) : t('system.overview.waiting') }}<span v-if="paused"> · {{ t('system.overview.paused') }}</span><span v-if="entry?.error && data"> · {{ t('system.overview.stale') }}</span></p>
      <div class="actions">
        <label class="field stats-interval"><span>{{ t('system.overview.interval') }}</span><span class="select-control"><select :value="interval" :disabled="saving" @change="saveInterval"><option v-if="![2, 5, 10, 30, 60].includes(interval)" :value="interval">{{ t('system.overview.seconds', { count: formatNumber(interval) }) }}</option><option v-for="seconds in [2, 5, 10, 30, 60]" :key="seconds" :value="seconds">{{ t('system.overview.seconds', { count: formatNumber(seconds) }) }}</option></select></span></label>
        <UiButton :label="t(paused ? 'system.overview.resume' : 'system.overview.pause')" :aria-pressed="paused" @click="paused = !paused"><Play v-if="paused" :size="16" /><Pause v-else :size="16" />{{ t(paused ? 'system.overview.resume' : 'system.overview.pause') }}</UiButton>
        <UiButton :label="t('system.overview.refresh')" :loading="loading" @click="refresh"><RefreshCw :size="16" />{{ t('system.overview.refresh') }}</UiButton>
      </div>
    </div>
    <EmptyState v-if="entry?.error === 'stats_unsupported'" module="system" :title="t('system.overview.unsupported', { system: entry.detail || na() })" :hint="t('system.overview.unsupportedHelp')"><UiButton :label="t('system.logs')" @click="system.tab = 'logs'" /></EmptyState>
    <template v-else>
      <div v-if="entry?.error" class="callout warning stats-error" role="alert"><p>{{ t(`errors.${entry.error}`) }}</p><pre v-if="entry.detail" class="system-status">{{ entry.detail }}</pre><UiButton :label="t('app.retry')" :loading="loading" @click="refresh" /></div>
      <p v-if="loading && !data" class="empty-inline" role="status">{{ t('app.loading') }}</p>
      <div v-if="data" class="stats-data" :class="{ 'stats-stale': entry?.error }">
        <section class="card stats-machine" :aria-label="t('system.overview.system')">
          <div><h2>{{ text(data.os) }}</h2><p class="mono">{{ text(data.hostname) }}</p></div>
          <dl class="stats-facts"><div><dt>{{ t('system.overview.kernel') }}</dt><dd>{{ text(data.kernel) }}</dd></div><div><dt>{{ t('system.overview.arch') }}</dt><dd>{{ text(data.arch) }}</dd></div><div><dt>{{ t('system.overview.uptime') }}</dt><dd>{{ uptime(data.uptime_secs) }}</dd></div></dl>
          <span v-if="data.reboot_required === true" class="chip warning-text"><TriangleAlert :size="16" />{{ t('system.overview.reboot') }}</span>
        </section>
        <div class="stats-grid">
          <section class="card stats-card" :aria-label="t('system.overview.cpu')">
            <header><h2>{{ t('system.overview.cpu') }}</h2><strong class="stats-value">{{ percent(data.cpu_percent) }}</strong></header>
            <p class="muted">{{ t('system.overview.load') }}: {{ data.load?.length ? data.load.map(number).join(' / ') : na() }} · {{ data.cores_percent.length ? t('system.overview.cores', { count: formatNumber(data.cores_percent.length) }, data.cores_percent.length) : na() }}</p>
            <div v-if="data.cores_percent.length" class="stats-cores stats-scroll" tabindex="0" role="region" :aria-label="t('system.overview.perCore')"><div v-for="(value, index) in data.cores_percent" :key="index" class="stats-core"><span>{{ t('system.overview.core', { count: formatNumber(index + 1) }) }}</span><meter v-if="finite(value)" min="0" max="100" :value="value" :aria-label="t('system.overview.core', { count: formatNumber(index + 1) })" :aria-valuetext="percent(value)" /><span>{{ percent(value) }}</span></div></div>
            <p v-else class="muted">{{ na() }}</p>
            <StatsHistory :samples="entry!.samples" field="cpu" :at="entry!.at!" :label="t('system.overview.cpu')" unit="%" />
          </section>
          <section class="card stats-card" :aria-label="t('system.overview.memory')">
            <header><h2>{{ t('system.overview.memory') }}</h2><strong class="stats-value">{{ percent(memoryPercent(data)) }}</strong></header>
            <dl class="stats-facts"><div><dt>{{ t('system.overview.used') }}</dt><dd>{{ size(memoryUsed(data)) }} / {{ size(data.memory?.total) }}</dd></div><div><dt>{{ t('system.overview.available') }}</dt><dd>{{ size(data.memory?.available) }}</dd></div><div><dt>{{ t('system.overview.swap') }}</dt><dd>{{ data.memory?.swap_total === 0 ? t('system.overview.noSwap') : `${size(data.memory?.swap_used)} / ${size(data.memory?.swap_total)}` }}</dd></div></dl>
            <StatsHistory :samples="entry!.samples" field="memory" :at="entry!.at!" :label="t('system.overview.memory')" unit="%" />
          </section>
          <section class="card stats-card" :aria-label="t('system.overview.disks')">
            <header><h2>{{ t('system.overview.disks') }}</h2></header>
            <div v-if="data.disks.length" class="stats-scroll stats-disks" tabindex="0" role="region" :aria-label="t('system.overview.mounts')"><div v-for="(disk, index) in data.disks" :key="index" class="stats-disk"><div class="stats-disk-heading"><strong class="mono">{{ text(disk.mount) }}</strong><span v-if="diskSeverity(disk.percent, disk.inodes_percent)" :class="`${diskSeverity(disk.percent, disk.inodes_percent)}-text`"><TriangleAlert :size="14" />{{ t(`system.overview.${diskSeverity(disk.percent, disk.inodes_percent)}`) }}</span></div><p class="muted stats-device">{{ text(disk.device) }} · {{ text(disk.fs) }}</p><p>{{ size(disk.used) }} / {{ size(disk.total) }} · {{ percent(disk.percent) }}</p><meter v-if="finite(disk.percent)" min="0" max="100" :value="disk.percent" :class="diskSeverity(disk.percent, disk.inodes_percent)" :aria-label="t('system.overview.diskSpace', { mount: disk.mount })" :aria-valuetext="percent(disk.percent)" /><p class="muted">{{ t('system.overview.inodes') }}: {{ percent(disk.inodes_percent) }}</p></div></div>
            <p v-else class="muted">{{ na() }}</p>
          </section>
          <section class="card stats-card" :aria-label="t('system.overview.network')">
            <header><h2>{{ t('system.overview.network') }}</h2></header>
            <div v-if="data.network.length" class="stats-scroll stats-interfaces" tabindex="0" role="region" :aria-label="t('system.overview.interfaces')"><div v-for="(net, index) in data.network" :key="index" class="stats-interface"><strong class="mono">{{ text(net.name) }}</strong><span>{{ t('system.overview.rx') }} {{ t('system.overview.rate', { value: size(net.rx) }) }}</span><span>{{ t('system.overview.tx') }} {{ t('system.overview.rate', { value: size(net.tx) }) }}</span></div></div>
            <p v-else class="muted">{{ na() }}</p>
            <StatsHistory :samples="entry!.samples" field="network" :at="entry!.at!" :label="t('system.overview.networkTotal')" :unit="t('system.overview.bytesPerSecond')" />
          </section>
          <section class="card stats-card stats-processes" :aria-label="t('system.overview.processes')">
            <header><div><h2>{{ t('system.overview.processes') }}</h2><p class="muted">{{ t('system.overview.processHelp') }}</p></div><label class="field"><span>{{ t('system.overview.sort') }}</span><span class="select-control"><select v-model="sort"><option value="cpu">{{ t('system.overview.cpu') }}</option><option value="memory">{{ t('system.overview.memory') }}</option></select></span></label></header>
            <div v-if="processes?.length" class="table-frame" tabindex="0" role="region" :aria-label="t('system.overview.processTable')"><table><thead><tr><th>{{ t('system.overview.processName') }}</th><th>{{ t('system.overview.pid') }}</th><th>{{ t('system.overview.user') }}</th><th>{{ t('system.overview.cpu') }}</th><th>{{ t('system.overview.memory') }}</th></tr></thead><tbody><tr v-for="(process, index) in processes" :key="index"><td>{{ text(process.name) }}</td><td>{{ process.pid }}</td><td>{{ text(process.user) }}</td><td>{{ percent(process.cpu_percent) }}</td><td>{{ size(process.memory) }}</td></tr></tbody></table></div>
            <p v-else class="muted">{{ na() }}</p>
          </section>
        </div>
      </div>
    </template>
  </section>
</template>
