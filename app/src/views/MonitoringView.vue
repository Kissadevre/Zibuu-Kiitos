<script setup lang="ts">
import { formatNumber } from "../utils/locale";
import EmptyState from "../components/EmptyState.vue";
import { ref, computed, watch, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { Plus, Info, Bell, Wrench } from 'lucide-vue-next';
import { useSystem } from '../stores/system';
import { monitors } from '../api';
import type { Monitor, MonitorDetail } from '../bindings';
import { useOperations } from '../stores/operations';
import { useWorkspace } from '../stores/workspace';
import { formatDate, percent } from '../utils/operations';
import CheckState from '../components/CheckState.vue';
import UptimeBar from '../components/UptimeBar.vue';
import MetricChart from '../components/MetricChart.vue';
import MonitorForm from '../components/MonitorForm.vue';
import ChannelsManager from '../components/ChannelsManager.vue';
import Modal from '../components/Modal.vue';
import UiButton from '../components/UiButton.vue';
const systemState = useSystem();
function viewLogs(hostId: string) { if (!s.isEnabled('system')) return; systemState.openLogs(hostId); s.go('system'); }
const o = useOperations(), s = useWorkspace(), { t } = useI18n(), selected = ref(''), days = ref(1), detail = ref<MonitorDetail>(), editing = ref(false), editMonitor = ref<Monitor>(), channelManager = ref(false), maintenance = ref(false), minutes = ref(60), deleting = ref(false), busy = ref(false);
let ticket = 0;
const rows = computed(() => o.monitors.filter(m => !o.monitorGroup || m.monitor.group_name === o.monitorGroup)), current = computed(() => o.monitors.find(m => m.monitor.id === selected.value));
const stateCounts = computed(() => [...new Set(o.monitors.map(m => m.status))].map(status => ({ status, count: o.monitors.filter(m => m.status === status).length })));
const coverage = computed(() => o.monitors.length ? o.monitors.reduce((n, m) => n + m.uptime_24h.coverage, 0) / o.monitors.length : null);
const chart = computed(() => {
    if (!detail.value)
        return { points: [] as [
                number,
                number | null
            ][], gaps: [] as [
                number,
                number
            ][], range: [Date.now() - 86400000, Date.now()] as [
                number,
                number
            ] };
    const d = detail.value, end = Date.now(), start = end - days.value * 86400000;
    const observed = d.observed.slice().sort((a, b) => a[0] - b[0]), gaps: [
        number,
        number
    ][] = [];
    let cursor = start;
    for (const [a, b] of observed) {
        if (a > cursor)
            gaps.push([cursor, Math.min(a, end)]);
        cursor = Math.max(cursor, b);
    }
    if (cursor < end)
        gaps.push([cursor, end]);
    const points: [
        number,
        number | null
    ][] = (d.results.length ? d.results.map(r => [r.ts_ms, r.latency_ms] as [
        number,
        number | null
    ]) : d.rollups.map(r => [r.hour_ts_ms, r.latency_avg] as [
        number,
        number | null
    ]));
    for (const [a, b] of gaps)
        points.push([(a + b) / 2, null]);
    return { points: points.sort((a, b) => a[0] - b[0]), gaps, range: [start, end] as [
            number,
            number
        ] };
});
async function loadDetail() { const id = selected.value, request = ++ticket; if (!id || !s.vault.unlocked || !s.isEnabled('monitoring'))
    return; try {
    const result = await monitors.detail(id, days.value);
    if (request === ticket && s.vault.unlocked && s.isEnabled('monitoring'))
        detail.value = result;
}
catch (e) {
    s.error(e);
} }
watch([selected, days], () => { detail.value = undefined; void loadDetail(); });
watch(() => current.value?.last?.ts_ms, () => void loadDetail());
watch(rows, value => { if (!value.some(m => m.monitor.id === selected.value))
    selected.value = value[0]?.monitor.id || ''; }, { immediate: true });
async function reload() { await o.refresh(); await loadDetail(); }
async function save() { editing.value = false; editMonitor.value = undefined; await reload(); }
async function checkNow() { if (!current.value)
    return; busy.value = true; await s.run(async () => { await monitors.checkNow(current.value!.monitor.id); await reload(); }); busy.value = false; }
async function toggle() { if (!current.value)
    return; await s.run(async () => { await monitors.setEnabled(selected.value, !current.value!.monitor.enabled); await reload(); }); }
async function maintain() { await s.run(async () => { await monitors.maintenance(selected.value, minutes.value); maintenance.value = false; await reload(); }); }
async function remove() { await s.run(async () => { await monitors.remove(selected.value); deleting.value = false; await reload(); }); }
onMounted(reload);
</script>
<template>
  <section class="page-scroll monitoring-view">
    <header class="view-header">
      <div>
        <h1>
          {{ t('modules.monitoring') }}
        </h1>
        <p>{{ t('monitoring.subtitle') }}</p>
      </div>
      <div class="actions">
        <UiButton :label="t('monitoring.channels')" @click="channelManager=true">
          <Bell :size="16" />
          {{ t('monitoring.channels') }}
        </UiButton>
        <UiButton v-if="o.monitors.length" primary :label="t('monitoring.new')" @click="editMonitor=undefined;editing=true">
          <Plus :size="17" />
          {{ t('monitoring.new') }}
        </UiButton>
      </div>
    </header>
    <div v-if="o.monitors.length" class="card monitor-overview">
      <div v-for="state in stateCounts" :key="state.status" class="monitor-state-count">
        <strong>{{ state.count }}</strong><CheckState :status="state.status" />
      </div>
      <div>
        <Info :size="26" />
        <span>{{ t('monitoring.coverage') }}</span>
        <strong>{{ percent(coverage) }}</strong>
      </div>
    </div>
    <EmptyState v-if="!o.monitors.length" module="monitoring" :title="t('monitoring.empty')">
      <UiButton primary :label="t('monitoring.new')" @click="editMonitor=undefined;editing=true" />
    </EmptyState>
    <div v-else class="monitor-layout">
      <section class="card monitor-list">
        <div class="table-frame">
          <table>
            <thead>
              <tr>
                <th>{{ t('monitoring.monitor') }}</th>
                <th>{{ t('monitoring.kind') }}</th>
                <th>{{ t('monitoring.latency') }}</th>
                <th>{{ t('monitoring.recent') }}</th>
                <th>{{ t("monitoring.hoursShort", { count: 24 }) }}</th>
                <th>{{ t("monitoring.daysShort", { count: 7 }) }}</th>
                <th>{{ t("monitoring.daysShort", { count: 30 }) }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in rows" :key="row.monitor.id" :class="{selected:row.monitor.id===selected}">
                <td>
                  <button class="plain monitor-name" @click="selected=row.monitor.id">
                    <strong>{{ row.monitor.name }}</strong>
                    <CheckState :status="row.status" />
                  </button>
                  <small class="muted mono">{{ row.monitor.target }}</small>
                </td>
                <td>{{ t(`monitoring.kind_${row.monitor.kind}`) }}</td>
                <td class="mono monitor-latency">
                  {{ row.last?.latency_ms == null ? '—' : formatNumber(row.last.latency_ms) }}
                  <span v-if="row.last?.latency_ms!=null"> {{ t('monitoring.milliseconds') }}</span>
                </td>
                <td>
                  <UptimeBar :rows="row.recent" :interval="row.monitor.interval_secs" />
                </td>
                <td v-for="(uptime,i) in [row.uptime_24h,row.uptime_7d,row.uptime_30d]" :key="i" :title="`${t('monitoring.coverage')}: ${percent(uptime.coverage)}`">{{ percent(uptime.uptime) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <p v-if="!rows.length" class="empty-inline">{{ t('app.noResults') }}</p>
        <footer class="monitor-legend">
          <CheckState status="up" />
          <CheckState status="down" />
          <span class="flex-line">
            <i class="gap-swatch" />
            {{ t('states.unknown') }}
          </span>
          <strong>{{ t('monitoring.gapHint') }}</strong>
        </footer>
      </section>
      <aside v-if="current" class="monitor-detail stack">
        <header class="section-heading">
          <div>
            <h2>{{ current.monitor.name }}</h2>
            <CheckState :status="current.status" />
          </div>
          <UiButton :label="t('app.edit')" @click="editMonitor=current.monitor;editing=true" />
        </header>
        <section class="card">
          <div class="section-heading">
            <h3>{{ t('monitoring.latency') }}</h3>
            <strong class="metric-number">
              {{ current.last?.latency_ms == null ? '—' : formatNumber(current.last.latency_ms) }}
              <small>{{ t('monitoring.milliseconds') }}</small>
            </strong>
            <span class="select-control"><select v-model="days" :aria-label="t('monitoring.range')">
              <option v-for="d in [1,7,30,90,365]" :key="d" :value="d">{{ t('monitoring.days',{count:d}) }}</option>
            </select></span>
          </div>
          <MetricChart :points="chart.points" :gaps="chart.gaps" :range="chart.range" :label="t('monitoring.latencyChart')" :unit="t('monitoring.milliseconds')" />
        </section>
        <section class="card">
          <h3>{{ t('monitoring.availability') }}</h3>
          <div class="availability-grid">
            <div v-for="(uptime,i) in [current.uptime_24h,current.uptime_7d,current.uptime_30d]" :key="i">
              <small>{{ t(i ? 'monitoring.daysShort' : 'monitoring.hoursShort', { count: [24,7,30][i] }) }}</small>
              <strong>{{ percent(uptime.uptime) }}</strong>
            </div>
          </div>
          <small class="muted">{{ t('monitoring.observedOnly') }}</small>
          <p class="coverage-line">
            {{ t('monitoring.coverage') }}
            <strong>{{ percent(current.uptime_24h.coverage) }}</strong>
          </p>
        </section>
        <div class="actions">
          <UiButton v-if="s.isEnabled('system') && current.monitor.host_id" :label="t('system.viewLogs')" @click="viewLogs(current.monitor.host_id)" />
          <UiButton :label="t('monitoring.checkNow')" :loading="busy" @click="checkNow" />
          <UiButton :label="t(current.monitor.enabled?'monitoring.pause':'monitoring.resume')" @click="toggle" />
          <UiButton :label="t('monitoring.maintenance')" @click="maintenance=true">
            <Wrench :size="16" />
            {{ t('monitoring.maintenance') }}
          </UiButton>
          <UiButton danger :label="t('app.delete')" @click="deleting=true" />
        </div>
        <section v-if="detail?.events.length" class="card monitor-events">
          <h3>{{ t('monitoring.events') }}</h3>
          <div v-for="(event,i) in detail.events" :key="i">
            <CheckState :status="event.to_status" />
            <small class="muted">{{ formatDate(event.ts_ms) }}</small>
            <p>{{ event.message }}</p>
          </div>
        </section>
      </aside>
    </div>
    <p v-if="o.monitors.length" class="callout monitor-note">
      <Info :size="19" />
      {{ t('monitoring.openNote') }}
    </p>
    <MonitorForm v-if="editing" :monitor="editMonitor" @close="editing=false" @saved="save" />
    <ChannelsManager v-if="channelManager" @close="channelManager=false" />
    <Modal v-if="maintenance" :title="t('monitoring.maintenance')" @close="maintenance=false">
      <form id="maintenance-form" @submit.prevent="maintain">
        <label class="field">
          <span>{{ t('monitoring.maintenanceMinutes') }}</span>
          <input v-model.number="minutes" type="number" min="0" required />
        </label>
        <p class="muted mt">{{ t('monitoring.maintenanceHint') }}</p>
      </form>
      <template #footer>
        <UiButton :label="t('app.cancel')" @click="maintenance=false" />
        <UiButton primary :label="t('app.save')" type="submit" form="maintenance-form" />
      </template>
    </Modal>
    <Modal v-if="deleting" :title="t('app.deleteNamed',{name:current?.monitor.name})" @close="deleting=false">
      <p>{{ t('app.deleteWarning') }}</p>
      <template #footer>
        <UiButton :label="t('app.cancel')" @click="deleting=false" />
        <UiButton danger :label="t('app.delete')" @click="remove" />
      </template>
    </Modal>
  </section>
</template>
