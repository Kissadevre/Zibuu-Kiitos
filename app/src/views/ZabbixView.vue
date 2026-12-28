<script setup lang="ts">
import { storeToRefs } from 'pinia';
import { useZabbixProblemState } from '../stores/zabbixProblems';
import { lowerCase } from '../utils/locale';
const { viewTab: tab, severity, search, itemsSearch, hours, hostId, itemId } = storeToRefs(useZabbixProblemState());
import { useZabbixProblems, problemKey } from '../composables/useZabbixProblems';
import EmptyState from "../components/EmptyState.vue";
import { useNavigation } from "../stores/navigation";
const navigation = useNavigation();
import { ref, reactive, computed, watch, onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { TriangleAlert, Plus, RefreshCw, Server, Link, ChartNoAxesCombined, CircleX } from 'lucide-vue-next';
import { zabbix } from '../api';
import type { ZabbixServer, ZabbixServerInput, ZHost, ZItem, ZPoint } from '../bindings';
import { useOperations } from '../stores/operations';
import { useWorkspace } from '../stores/workspace';
import { formatDate } from '../utils/operations';
import SeverityBadge from '../components/SeverityBadge.vue';
import MetricChart from '../components/MetricChart.vue';
import Modal from '../components/Modal.vue';
import UiButton from '../components/UiButton.vue';
const o = useOperations(), s = useWorkspace(), { t } = useI18n(), servers = ref<ZabbixServer[]>([]), hostList = ref<ZHost[]>([]), itemList = ref<ZItem[]>([]), series = ref<ZPoint[]>([]), editing = ref(false), editId = ref<string | null>(null), hasToken = ref(false), busy = ref(false), deleting = ref<ZabbixServer>(), manage = ref(false);
const draft = reactive<ZabbixServerInput>({ name: '', url: '', token: null, verify_tls: true, poll_interval_secs: 30, min_severity_notify: 3 });
const problems = computed(() => o.problems.flatMap(server => server.problems.map(problem => ({ server, problem }))).filter(({ server, problem }) => (!o.zabbixServer || server.server_id === o.zabbixServer) && (!severity.value || problem.severity === Number(severity.value)) && (!search.value || problem.hosts.some(h => lowerCase(h.name).includes(lowerCase(search.value))))));
const allProblems = computed(() => o.problems.flatMap(server => server.problems.map(problem => ({ server, problem }))));
const bulk = useZabbixProblems(problems, allProblems, () => load(true));
const { selectedRows, selected, closing, action, message, alsoAcknowledge, acknowledgeOthers, updating, result, dialogRows, closable, serverSummary, confirmLabel, allSelected, indeterminate, selectable } = bulk;
const activeServer = computed(() => o.zabbixServer || servers.value[0]?.id || '');
const item = computed(() => itemList.value.find(i => i.itemid === itemId.value));
const numeric = computed(() => item.value && [0, 3].includes(item.value.value_type));
const points = computed(() => series.value.map(p => [p.clock * 1000, p.value] as [
    number,
    number | null
]));
let hostTicket = 0, itemTicket = 0, seriesTicket = 0;
async function load(refresh = false) { if (!s.vault.unlocked) return; await s.run(async () => { const list = await zabbix.servers(); const data = await zabbix.problems(refresh); if (s.vault.unlocked && s.isEnabled('zabbix')) { servers.value = list; o.problems = data; } }); }
function edit(server?: ZabbixServer) { editId.value = server?.id ?? null; hasToken.value = !!server?.has_token; Object.assign(draft, { name: server?.name || '', url: server?.url || 'https://zabbix.example.com', token: null, verify_tls: server?.verify_tls ?? true, poll_interval_secs: server?.poll_interval_secs ?? 30, min_severity_notify: server?.min_severity_notify ?? 3 }); manage.value = false; editing.value = true; }
async function save() { busy.value = true; try {
    await zabbix.saveServer(editId.value, { ...draft, token: draft.token || null });
    draft.token = null;
    editing.value = false;
    await load(true);
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
async function remove() { if (!deleting.value)
    return; await s.run(async () => { await zabbix.removeServer(deleting.value!.id); if (o.zabbixServer === deleting.value!.id)
    o.zabbixServer = ''; deleting.value = undefined; await load(true); }); }
async function loadHosts() {
    const request = ++hostTicket; hostList.value = [];
    if (!activeServer.value) { hostId.value = ''; itemId.value = ''; itemList.value = []; series.value = []; return; }
    await s.run(async () => {
        const result = await zabbix.hosts(activeServer.value);
        if (request !== hostTicket) return;
        hostList.value = result;
        const next = result.find(host => host.hostid === hostId.value)?.hostid || result[0]?.hostid || '';
        if (hostId.value === next) await loadItems();
        else hostId.value = next;
    });
}
async function loadItems() {
    const request = ++itemTicket; itemList.value = []; series.value = [];
    if (!activeServer.value || !hostId.value) { itemId.value = ''; return; }
    await s.run(async () => {
        const result = await zabbix.items(activeServer.value, hostId.value, itemsSearch.value || null);
        if (request !== itemTicket) return;
        itemList.value = result;
        const next = result.find(i => i.itemid === itemId.value)?.itemid || result.find(i => [0, 3].includes(i.value_type))?.itemid || result[0]?.itemid || '';
        if (itemId.value === next) await loadSeries();
        else itemId.value = next;
    });
}
async function loadSeries() { const request = ++seriesTicket; series.value = []; if (!item.value || !numeric.value)
    return; const to = Math.floor(Date.now() / 1000); await s.run(async () => { const result = await zabbix.series(activeServer.value, item.value!, to - hours.value * 3600, to); if (request === seriesTicket)
    series.value = result; }); }
async function autoLink() { await s.run(async () => { const count = await zabbix.autoLink(activeServer.value); s.notify(t('zabbix.linkedCount', { count })); }); }
watch(activeServer, loadHosts);
watch(hostId, loadItems);
watch([itemId, hours], loadSeries);
onMounted(async () => { await load(); await loadHosts(); });
onBeforeUnmount(() => { hostTicket++; itemTicket++; seriesTicket++; });
</script>
<template>
  <section class="page-scroll zabbix-view">
    <header class="view-header">
      <div>
        <h1>
          {{ t('modules.zabbix') }}
        </h1>
        <p>{{ t('zabbix.subtitle') }}</p>
      </div>
      <div class="actions">
        <UiButton :label="t('zabbix.servers')" @click="manage=true">
          <Server :size="16" />
          {{ t('zabbix.servers') }}
        </UiButton>
        <UiButton v-if="servers.length" primary :label="t('zabbix.newServer')" @click="edit()">
          <Plus :size="17" />
          {{ t('zabbix.newServer') }}
        </UiButton>
      </div>
    </header>
    <EmptyState v-if="!servers.length" module="zabbix" :title="t('zabbix.empty')"><UiButton primary :label="t('zabbix.newServer')" @click="edit()" /></EmptyState>
    <template v-else>
    <div class="section-heading zabbix-toolbar">
      <div class="segmented" role="tablist" :aria-label="t('modules.zabbix')">
        <button v-for="value in ['problems','hosts']" :key="value" role="tab" :aria-selected="tab===value" :class="{selected:tab===value}" @click="tab=value">
          {{ t(`zabbix.${value}`) }}
          <span v-if="value==='problems'" class="count">{{ o.problemCount }}</span>
        </button>
      </div>
      <UiButton :label="t('app.refresh')" @click="load(true)">
        <RefreshCw :size="16" />
        {{ t('app.refresh') }}
      </UiButton>
    </div>
    <div class="zabbix-filters">
      <label v-if="navigation.collapsed" class="field">
        <span class="sr-only">{{ t('zabbix.server') }}</span>
        <span class="select-control"><select v-model="o.zabbixServer">
          <option value="">{{ t('zabbix.allServers') }}</option>
          <option v-for="server in servers" :key="server.id" :value="server.id">{{ server.name }}</option>
        </select></span>
      </label>
      <label v-if="tab==='problems'" class="field">
        <span class="sr-only">{{ t('zabbix.severity') }}</span>
        <span class="select-control"><select v-model="severity">
          <option value="">{{ t('zabbix.allSeverities') }}</option>
          <option v-for="n in 6" :key="n" :value="String(n-1)">{{ t(`zabbix.severity${n-1}`) }}</option>
        </select></span>
      </label>
      <label v-if="tab==='problems'" class="field grow">
        <span class="sr-only">{{ t('zabbix.searchHost') }}</span>
        <input v-model="search" :placeholder="t('zabbix.searchHost')" />
      </label>
    </div>
    <div v-for="server in o.problems.filter(p=>!p.ok)" :key="server.server_id" class="callout danger" role="alert">
      <TriangleAlert :size="18" />
      <span>
        <strong>{{ server.server_name }}</strong>
        ·
        {{ server.error }}
      </span>
    </div>
    <template v-if="tab==='problems'">
      <div class="zabbix-selection-slot">
        <div class="zabbix-selection" :class="{ 'selection-hidden': !selectedRows.length }" :inert="!selectedRows.length || updating">
          <strong role="status">{{ t('zabbix.selected', { count: selectedRows.length }) }}</strong>
          <UiButton :label="t('zabbix.acknowledge')" :disabled="updating" @click="bulk.open('acknowledge')" />
          <UiButton danger :label="t('zabbix.closeProblems')" :disabled="updating" @click="bulk.open('close')" />
          <UiButton :label="t('zabbix.clearSelection')" :disabled="updating" @click="bulk.clear" />
        </div>
      </div>
      <div v-if="result" class="callout zabbix-result" :class="{ danger: result.failed.length }" :role="result.failed.length ? 'alert' : 'status'">
        <p>{{ t('zabbix.updateResult', { done: result.done, failed: result.failed.length }) }}</p>
        <ul v-if="result.failed.length"><li v-for="failure in result.failed" :key="failure.key">{{ failure.name }} · {{ failure.server }}: {{ failure.error }}</li></ul>
      </div>
      <section class="card zabbix-problems table-frame">
        <table>
          <thead>
            <tr>
              <th class="zabbix-select"><input type="checkbox" :aria-label="t('zabbix.selectVisible')" :checked="allSelected" :indeterminate="indeterminate" :disabled="updating || !selectable.length" @change="bulk.toggleAll" /></th>
              <th>{{ t('zabbix.severity') }}</th>
              <th>{{ t('zabbix.problem') }}</th>
              <th>{{ t('zabbix.host') }}</th>
              <th>{{ t('zabbix.server') }}</th>
              <th>{{ t('zabbix.duration') }}</th>
              <th>{{ t('app.actions') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in problems" :key="problemKey(row)" :class="{ selected: selected.has(problemKey(row)) }">
              <td class="zabbix-select"><input type="checkbox" :aria-label="t('zabbix.selectProblem', { name: row.problem.name, host: row.problem.hosts.map(h=>h.name).join(', '), server: row.server.server_name })" :checked="selected.has(problemKey(row))" :disabled="updating || closing.has(problemKey(row))" @click="bulk.toggle(row, $event)" /></td>
              <td>
                <SeverityBadge :severity="row.problem.severity" />
              </td>
              <td>
                <strong>{{ row.problem.name }}</strong>
                <small v-if="row.problem.opdata" class="muted block">{{ row.problem.opdata }}</small>
                <small v-if="row.problem.suppressed" class="muted">{{ t('zabbix.suppressed') }}</small>
              </td>
              <td>{{ row.problem.hosts.map(h=>h.name).join(', ') }}</td>
              <td>{{ row.server.server_name }}</td>
              <td :title="formatDate(row.problem.clock*1000)">{{ t('zabbix.minutes',{count:Math.max(0,Math.floor((Date.now()/1000-row.problem.clock)/60))}) }}</td>
              <td>
                <span v-if="closing.has(problemKey(row))" role="status" class="muted">{{ t('zabbix.closing') }}</span>
                <div v-else class="actions">
                  <span v-if="row.problem.acknowledged" class="success-text">✓ {{ t('zabbix.acknowledged') }}</span>
                  <UiButton v-else :label="t('zabbix.acknowledge')" :disabled="updating" @click="bulk.open('acknowledge', row)" />
                  <UiButton danger iconOnly :aria-label="t('zabbix.closeProblem')" :title="t('zabbix.closeProblem')" :disabled="updating" @click="bulk.open('close', row)"><CircleX :size="16" aria-hidden="true" /></UiButton>
                </div>
              </td>
            </tr>
          </tbody>
        </table>
        <p v-if="!problems.length" class="empty-inline">{{ t('zabbix.noProblems') }}</p>
      </section>
    </template>
    <template v-else>
      <header class="section-heading mt">
        <h2>{{ t('zabbix.hosts') }}</h2>
        <UiButton :disabled="!activeServer" :label="t('zabbix.autoLink')" @click="autoLink">
          <Link :size="16" />
          {{ t('zabbix.autoLink') }}
        </UiButton>
      </header>
      <section class="card table-frame zabbix-hosts">
        <table>
          <thead>
            <tr>
              <th>{{ t('zabbix.host') }}</th>
              <th>{{ t('hosts.address') }}</th>
              <th>{{ t('hosts.groups') }}</th>
              <th>{{ t('sftp.state') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="host in hostList" :key="host.hostid" :class="{selected:hostId===host.hostid}">
              <td>
                <button class="plain text-link" @click="hostId=host.hostid">{{ host.name||host.host }}</button>
              </td>
              <td class="mono">{{ host.addresses.join(', ') }}</td>
              <td>{{ host.groups.join(', ') }}</td>
              <td>{{ t(host.status===0?'monitoring.enabled':'states.paused') }}</td>
            </tr>
          </tbody>
        </table>
        <p v-if="!hostList.length" class="empty-inline">{{ t('app.empty') }}</p>
      </section>
    </template>
    <section v-if="activeServer && hostList.length" class="card zabbix-metrics mt">
      <header class="section-heading">
        <h2>
          <ChartNoAxesCombined :size="22" />
          {{ t('zabbix.metrics') }}
        </h2>
        <small class="chip">{{ servers.find(server=>server.id===activeServer)?.name }}</small>
      </header>
      <div class="metric-controls">
        <label class="field">
          <span>{{ t('zabbix.host') }}</span>
          <span class="select-control"><select :aria-label="t('zabbix.host')" v-model="hostId">
            <option v-for="host in hostList" :key="host.hostid" :value="host.hostid">{{ host.name||host.host }}</option>
          </select></span>
        </label>
        <form class="field" @submit.prevent="loadItems">
          <label>
            {{ t('zabbix.itemSearch') }}
            <input v-model="itemsSearch" :placeholder="t('zabbix.itemSearch')" />
          </label>
          <button class="sr-only" type="submit">{{ t('app.search') }}</button>
        </form>
        <label class="field grow">
          <span>{{ t('zabbix.item') }}</span>
          <span class="select-control"><select :aria-label="t('zabbix.item')" v-model="itemId">
            <option v-for="metric in itemList" :key="metric.itemid" :value="metric.itemid">{{ metric.name }} · {{ metric.lastvalue }} {{ metric.units }}</option>
          </select></span>
        </label>
      </div>
      <div class="section-heading mt">
        <strong>
          {{ item?.name }}
          <span class="text-link">{{ item?.lastvalue }} {{ item?.units }}</span>
        </strong>
        <div class="segmented" :aria-label="t('monitoring.range')">
          <button v-for="h in [1,6,24,168,720]" :key="h" :class="{selected:hours===h}" :aria-pressed="hours===h" @click="hours=h">{{ t(h<168 ? 'monitoring.hoursShort' : 'monitoring.daysShort', { count: h<168 ? h : h/24 }) }}</button>
        </div>
      </div>
      <MetricChart v-if="numeric" :points="points" :label="item?.name||t('zabbix.metrics')" :unit="item?.units" />
      <p v-else class="empty-inline">{{ t('zabbix.numericOnly') }}</p>
      <small class="muted">{{ t('zabbix.seriesHint') }}</small>
    </section>
    </template>
    <Modal v-if="editing" :title="t(editId?'zabbix.editServer':'zabbix.newServer')" @close="!busy && (editing=false,draft.token=null)">
      <form id="zabbix-form" class="stack" @submit.prevent="save">
        <label class="field">
          <span>{{ t('app.name') }}</span>
          <input v-model="draft.name" required autofocus />
        </label>
        <label class="field">
          <span>{{ t('zabbix.url') }}</span>
          <input v-model="draft.url" type="url" required />
        </label>
        <label class="field">
          <span>{{ t('zabbix.token') }}</span>
          <input v-model="draft.token" type="password" autocomplete="new-password" :required="!hasToken" :placeholder="hasToken?t('monitoring.savedPlaceholder'):undefined" />
        </label>
        <p v-if="hasToken" class="muted">{{ t('monitoring.savedSecret') }}</p>
        <label class="check">
          <input v-model="draft.verify_tls" type="checkbox" />
          {{ t('monitoring.verifyTls') }}
        </label>
        <label class="field">
          <span>{{ t('zabbix.pollInterval') }}</span>
          <input v-model.number="draft.poll_interval_secs" type="number" min="10" required />
        </label>
        <label class="field">
          <span>{{ t('zabbix.minSeverity') }}</span>
          <span class="select-control"><select :aria-label="t('zabbix.minSeverity')" v-model.number="draft.min_severity_notify">
            <option v-for="n in 6" :key="n" :value="n-1">{{ t(`zabbix.severity${n-1}`) }}</option>
          </select></span>
        </label>
        <p class="callout">{{ t('zabbix.validateHint') }}</p>
      </form>
      <template #footer>
        <UiButton :label="t('app.cancel')" :disabled="busy" @click="editing=false;draft.token=null" />
        <UiButton primary :label="t(editId ? 'app.save' : 'app.create')" :loading="busy" type="submit" form="zabbix-form" />
      </template>
    </Modal>
    <Modal v-if="manage" :title="t('zabbix.servers')" wide @close="manage=false">
      <div v-for="server in servers" :key="server.id" class="entity-row">
        <div>
          <strong>{{ server.name }}</strong>
          <small class="mono muted block">{{ server.url }} · {{ server.api_version }}</small>
        </div>
        <div class="actions">
          <UiButton :label="t('app.edit')" @click="edit(server)" />
          <UiButton danger :label="t('app.delete')" @click="manage=false;deleting=server" />
        </div>
      </div>
      <p v-if="!servers.length">{{ t('app.empty') }}</p>
    </Modal>
    <Modal v-if="action" :title="t(action==='close'?'zabbix.closeProblems':'zabbix.acknowledge')" :blocking="updating" @close="!updating && (action='')">
      <form id="problem-update-form" class="stack zabbix-update-form" @submit.prevent="bulk.submit">
        <p>{{ t('zabbix.actionSummary', { count: dialogRows.length, servers: serverSummary }) }}</p>
        <ul class="zabbix-targets"><li v-for="row in dialogRows" :key="problemKey(row)">{{ row.problem.name }} · {{ row.server.server_name }}</li></ul>
        <template v-if="action==='close'">
          <p>{{ t('zabbix.closeCount', { count: closable.length }) }}</p>
          <p v-if="dialogRows.length>closable.length" class="callout">{{ t('zabbix.cannotClose', { count: dialogRows.length-closable.length }) }}</p>
          <label class="check"><input v-model="alsoAcknowledge" type="checkbox" :disabled="updating" />{{ t('zabbix.alsoAcknowledge') }}</label>
          <label v-if="dialogRows.length>closable.length" class="check"><input v-model="acknowledgeOthers" type="checkbox" :disabled="updating" />{{ t('zabbix.acknowledgeOthers') }}</label>
          <p v-if="acknowledgeOthers">{{ t('zabbix.acknowledgeOtherCount', { count: dialogRows.length-closable.length }) }}</p>
        </template>
        <label class="field"><span>{{ t('zabbix.message') }}</span><textarea v-model="message" rows="3" :disabled="updating" /></label>
      </form>
      <template #footer>
        <UiButton :label="t('app.cancel')" :disabled="updating" @click="action=''" />
        <UiButton :primary="action!=='close'" :danger="action==='close'" :label="confirmLabel" :disabled="!dialogRows.length || (action==='close' && !closable.length)" :loading="updating" type="submit" form="problem-update-form" />
      </template>
    </Modal>
    <Modal v-if="deleting" :title="t('app.deleteNamed',{name:deleting.name})" @close="deleting=undefined">
      <p>{{ t('app.deleteWarning') }}</p>
      <template #footer>
        <UiButton :label="t('app.cancel')" @click="deleting=undefined" />
        <UiButton danger :label="t('app.delete')" @click="remove" />
      </template>
    </Modal>
  </section>
</template>
