<script setup lang="ts">
import { lowerCase } from '../utils/locale';
import EmptyState from "../components/EmptyState.vue";
import { useNavigation } from "../stores/navigation";
const navigation = useNavigation();
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { RefreshCw, CircleCheck, CircleX, CirclePause, ShieldAlert } from 'lucide-vue-next';
import { system, isBackendError } from '../api';
import type { SystemUnit, UnitAction } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { useSystem } from '../stores/system';
import { useSudo } from '../stores/sudo';
import { filterUnits, unitCounts, unitActions, needsUnitConfirmation, canConfirmUnit, type UnitFilter, type FileStateFilter } from '../utils/system';
import UiButton from '../components/UiButton.vue';
import Modal from '../components/Modal.vue';
import SystemLogs from '../components/SystemLogs.vue';
import ServerOverview from '../components/ServerOverview.vue';
const { t, te } = useI18n(), workspace = useWorkspace(), state = useSystem(), sudo = useSudo();
if (!workspace.hosts.some(h => h.id === state.hostId)) state.hostId = workspace.selectedHostId || workspace.hosts[0]?.id || '';
const detailPanel = ref<HTMLElement>();
const units = ref<SystemUnit[]>([]), loading = ref(false), error = ref(''), detail = ref(''), selected = ref(''), statusLoading = ref(false), statusError = ref(''), statusErrorDetail = ref(''), errorDetail = ref('');
const query = ref(''), filter = ref<UnitFilter>('all'), fileState = ref<FileStateFilter>('all'), busy = ref(false);
const confirmation = ref<{ hostId: string; hostName: string; unit: SystemUnit; action: UnitAction }>(), typed = ref('');
const rows = computed(() => filterUnits(units.value, query.value, filter.value, fileState.value)), counts = computed(() => unitCounts(units.value));
const current = computed(() => units.value.find(u => u.name === selected.value));
const needsName = computed(() => confirmation.value && needsUnitConfirmation(confirmation.value.unit, confirmation.value.action));
const canConfirm = computed(() => !!confirmation.value && canConfirmUnit(confirmation.value.unit, confirmation.value.action, typed.value));
let generation = 0, statusGeneration = 0, disposed = false;
const tabs = ['overview', 'services', 'logs'] as const;
function switchTab(offset: number) { const tab = tabs[(tabs.indexOf(state.tab) + offset + tabs.length) % tabs.length]!; state.tab = tab; void nextTick(() => document.getElementById(`system-${tab}-tab`)?.focus()); }
function message(e: unknown) { return isBackendError(e) ? e.code : 'io'; }
async function refresh() {
  const host = state.hostId, ticket = ++generation;
  if (state.tab !== 'services') return;
  if (!host) { units.value = []; loading.value = false; error.value = ''; errorDetail.value = ''; return; }
  loading.value = true; error.value = ''; errorDetail.value = '';
  try { const result = await sudo.run(host, () => system.units(host)); if (!disposed && ticket === generation && host === state.hostId && state.tab === 'services') { units.value = result; if (selected.value) await loadStatus(); } }
  catch (e) { if (!disposed && ticket === generation) { error.value = message(e); errorDetail.value = isBackendError(e) ? e.detail : ''; units.value = []; } }
  finally { if (!disposed && ticket === generation) loading.value = false; }
}
async function loadStatus() {
  const host = state.hostId, unit = selected.value, ticket = ++statusGeneration;
  detail.value = ''; statusError.value = ''; statusErrorDetail.value = ''; statusLoading.value = false;
  if (!host || !unit) return;
  statusLoading.value = true;
  try { const result = await sudo.run(host, () => system.unitStatus(host, unit)); if (!disposed && ticket === statusGeneration) detail.value = result; }
  catch (e) { if (!disposed && ticket === statusGeneration) { statusError.value = message(e); statusErrorDetail.value = isBackendError(e) ? e.detail : ''; } }
  finally { if (!disposed && ticket === statusGeneration) statusLoading.value = false; }
}
function ask(unit: SystemUnit, action: UnitAction) {
  typed.value = ''; confirmation.value = { hostId: state.hostId, hostName: workspace.hosts.find(h => h.id === state.hostId)?.name || state.hostId, unit: { ...unit }, action };
}
async function execute() {
  const c = confirmation.value; if (!c || busy.value || !canConfirm.value) return;
  const confirm = needsUnitConfirmation(c.unit, c.action) ? typed.value : null;
  busy.value = true;
  try {
    await sudo.run(c.hostId, () => system.unitAction(c.hostId, c.unit.name, c.action, confirm));
    if (disposed) return;
    confirmation.value = undefined; workspace.notify(t('system.actionDone', { name: c.unit.name }));
    if (state.hostId === c.hostId) await refresh();
  } catch (e) { if (!disposed) workspace.error(e); }
  finally { busy.value = false; }
}
function stateLabel(value: string) { return t(te(`system.states.${value}`) ? `system.states.${value}` : 'system.states.unknown'); }
function fileLabel(value: string) { return t(te(`system.fileStates.${value}`) ? `system.fileStates.${value}` : 'system.fileStates.unknown'); }
watch(() => state.hostId, () => { generation++; statusGeneration++; loading.value = false; selected.value = ''; units.value = []; confirmation.value = undefined; query.value = ''; filter.value = 'all'; fileState.value = 'all'; void refresh(); }, { immediate: true });
watch(() => state.tab, tab => { generation++; statusGeneration++; loading.value = false; if (tab === 'services') void refresh(); });
watch(selected, () => { void loadStatus(); if (selected.value) void nextTick(() => detailPanel.value?.scrollIntoView({ block: 'nearest' })); });
const narrow = matchMedia('(max-width: 600px)');
function fitNavigation() { if (narrow.matches) navigation.collapsed = true; }
onMounted(() => { fitNavigation(); narrow.addEventListener('change', fitNavigation); });
onBeforeUnmount(() => { narrow.removeEventListener('change', fitNavigation); disposed = true; generation++; statusGeneration++; });
</script>
<template>
  <section class="system-view page-scroll">
    <header class="view-header system-heading">
      <div><h1>{{ t('system.title') }}</h1><p>{{ t('system.subtitle') }}</p></div>
      <div v-if="workspace.hosts.length" class="system-host-control"><label v-if="navigation.collapsed" class="field"><span>{{ t('system.host') }}</span><span class="select-control"><select v-model="state.hostId" :disabled="busy"><option value="">{{ t('system.chooseHost') }}</option><option v-for="host in workspace.hosts" :key="host.id" :value="host.id">{{ host.name }}</option></select></span></label><UiButton v-if="state.tab === 'services'" :label="t('system.refresh')" :disabled="loading || busy || !state.hostId" @click="refresh"><RefreshCw :size="16" />{{ t('system.refresh') }}</UiButton></div>
    </header>
    <div v-if="workspace.hosts.length" class="system-tabs" role="tablist" :aria-label="t('system.title')"><button v-for="tab in tabs" :id="`system-${tab}-tab`" :key="tab" role="tab" :aria-selected="state.tab === tab" :aria-controls="`system-${tab}`" :tabindex="state.tab === tab ? 0 : -1" @click="state.tab = tab" @keydown.right.prevent="switchTab(1)" @keydown.left.prevent="switchTab(-1)" @keydown.home.prevent="switchTab(-tabs.indexOf(state.tab))" @keydown.end.prevent="switchTab(2 - tabs.indexOf(state.tab))">{{ t(tab === 'overview' ? 'system.overview.title' : `system.${tab}`) }}</button></div>
    <EmptyState v-if="!workspace.hosts.length" module="system" :title="t('app.noHosts')"><UiButton primary :label="t('app.openHosts')" @click="workspace.go('hosts')" /></EmptyState>
    <p v-else-if="!state.hostId" class="empty-inline">{{ t('system.chooseHost') }}</p>
    <div v-if="workspace.hosts.length && state.hostId" v-show="state.tab === 'overview'" id="system-overview" role="tabpanel" aria-labelledby="system-overview-tab"><ServerOverview /></div>
    <div v-if="workspace.hosts.length" v-show="state.tab === 'services'" id="system-services" role="tabpanel" aria-labelledby="system-services-tab">
      <p v-if="loading" class="empty-inline" role="status">{{ t('app.loading') }}</p>
      <EmptyState v-else-if="error === 'systemd_missing'" module="system" :title="t('system.noSystemd')" :hint="t('system.noSystemdHelp')"><UiButton :label="t('system.logs')" @click="state.tab = 'logs'" /></EmptyState>
      <div v-else-if="error" class="callout warning" role="alert"><p>{{ t(`errors.${error}`) }}</p><pre v-if="errorDetail" class="system-status">{{ errorDetail }}</pre><UiButton :label="t('app.retry')" @click="refresh" /></div>
      <template v-else-if="state.hostId">
        <div class="system-summary"><span>{{ t('system.total', { count: counts.total }) }}</span><span><CircleCheck class="success-text" :size="16" />{{ t('system.running', { count: counts.running }) }}</span><button class="plain" :class="{ 'danger-text': counts.failed > 0 }" @click="filter = filter === 'failed' ? 'all' : 'failed'" :aria-pressed="filter === 'failed'"><CircleX :size="16" />{{ t('system.failed', { count: counts.failed }) }}</button></div>
        <div class="system-filters"><label class="field system-search"><span class="sr-only">{{ t('system.search') }}</span><input v-model="query" :placeholder="t('system.search')" /></label><label class="field"><span>{{ t('system.state') }}</span><span class="select-control"><select v-model="filter"><option value="all">{{ t('system.all') }}</option><option v-for="value in ['running', 'failed', 'inactive']" :key="value" :value="value">{{ stateLabel(value) }}</option></select></span></label><label class="field"><span>{{ t('system.startup') }}</span><span class="select-control"><select v-model="fileState"><option value="all">{{ t('system.all') }}</option><option v-for="value in ['enabled', 'disabled']" :key="value" :value="value">{{ fileLabel(value) }}</option></select></span></label></div>
        <div class="system-services-layout">
          <div class="system-unit-list"><div class="table-frame" tabindex="0" role="region" :aria-label="t('system.serviceTable')"><table><thead><tr><th>{{ t('system.name') }}</th><th>{{ t('system.description') }}</th><th>{{ t('system.status') }}</th><th>{{ t('system.unitFileState') }}</th></tr></thead><tbody><tr v-for="unit in rows" :key="unit.name" :class="{ 'system-failed': unit.active === 'failed', selected: selected === unit.name }" :data-testid="`unit-${unit.name}`"><td><button class="plain system-unit-name" @click="selected === unit.name ? loadStatus() : (selected = unit.name)">{{ unit.name }}</button><span v-if="unit.critical" class="system-critical"><ShieldAlert :size="13" />{{ t('system.critical') }}</span></td><td>{{ unit.description }}</td><td><span class="system-state" :class="unit.active"><CircleX v-if="unit.active === 'failed'" :size="13" /><CircleCheck v-else-if="unit.active === 'active'" :size="13" /><CirclePause v-else :size="13" />{{ stateLabel(unit.active) }}</span><small class="muted system-substate">{{ t('system.subState', { state: te(`system.subStates.${unit.sub}`) ? t(`system.subStates.${unit.sub}`) : unit.sub }) }}</small></td><td><span class="chip">{{ fileLabel(unit.unit_file_state) }}</span></td></tr></tbody></table></div><p v-if="!rows.length" class="empty-inline">{{ t('system.empty') }}</p></div>
          <section v-if="current" ref="detailPanel" class="system-unit-detail card" :aria-label="t('system.statusTitle', { name: current.name })"><header><h2>{{ current.name }}</h2><span v-if="current.critical" class="system-critical"><ShieldAlert :size="14" />{{ t('system.critical') }}</span></header><p class="muted">{{ current.description }}</p><div class="actions"><UiButton v-for="action in unitActions(current)" :key="action" :label="t(`system.${action}`)" :disabled="busy || loading" @click="ask(current, action)" /><UiButton :label="t('system.viewLogs')" @click="state.openLogs(state.hostId, current.name)" /></div><p v-if="statusLoading" role="status">{{ t('app.loading') }}</p><div v-else-if="statusError" class="callout warning" role="alert">{{ t(`errors.${statusError}`) }}<pre v-if="statusErrorDetail" class="system-status">{{ statusErrorDetail }}</pre><UiButton :label="t('app.retry')" @click="loadStatus" /></div><pre v-else class="system-status">{{ detail }}</pre></section>
          <p v-else class="system-select-hint">{{ t('system.selectUnit') }}</p>
        </div>
      </template>
    </div>
    <div v-if="workspace.hosts.length" v-show="state.tab === 'logs'" id="system-logs" role="tabpanel" aria-labelledby="system-logs-tab"><SystemLogs v-if="state.hostId" :key="state.hostId" :hostId="state.hostId" /></div>
    <Modal v-if="confirmation" :title="t('system.actionTitle', { action: t(`system.${confirmation.action}`), name: confirmation.unit.name })" :blocking="busy" @close="confirmation = undefined">
      <form id="system-action-form" @submit.prevent="execute"><p>{{ t('system.confirmAction', { action: lowerCase(t(`system.${confirmation.action}`)), name: confirmation.unit.name, host: confirmation.hostName }) }}</p><template v-if="needsName"><p class="callout warning" role="alert"><ShieldAlert :size="20" />{{ t('system.criticalWarning') }}</p><label class="field"><span>{{ t('system.typeName', { name: confirmation.unit.name }) }}</span><input v-model="typed" autocomplete="off" spellcheck="false" :disabled="busy" /></label></template></form>
      <template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="confirmation = undefined" /><UiButton primary :label="t('app.confirm')" form="system-action-form" type="submit" :disabled="!canConfirm" :loading="busy" /></template>
    </Modal>
  </section>
</template>
