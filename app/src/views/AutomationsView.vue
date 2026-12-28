<script setup lang="ts">
import { ref, computed, watch, onMounted, nextTick } from 'vue';
import { useI18n } from 'vue-i18n';
import { Play, Plus, Clock, Code, Save, Info, Activity as ActivityIcon } from 'lucide-vue-next';
import { useNavigation } from '../stores/navigation';
import { automations } from '../api';
import type { Automation, AutomationInput, AutomationPreview, AutomationRun, RunHost } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { useOperations } from '../stores/operations';
import { cronResult, formatDate } from '../utils/operations';
import UiButton from '../components/UiButton.vue';
import Modal from '../components/Modal.vue';
import StepsEditor from '../components/StepsEditor.vue';
import VariablesEditor from '../components/VariablesEditor.vue';
import SnippetsManager from '../components/SnippetsManager.vue';
import CheckState from '../components/CheckState.vue';
const navigation = useNavigation(), pendingSelection = ref<string>();
const s = useWorkspace(), o = useOperations(), { t } = useI18n(), items = ref<Automation[]>([]), selected = ref(''), tab = ref('editor'), snippetManager = ref(false), busy = ref(false), deleting = ref(false), preview = ref<AutomationPreview>(), previewMode = ref<'simulation' | 'confirm'>('simulation'), showVariables = ref(false), variableValues = ref<Record<string, string>>({}), runs = ref<AutomationRun[]>([]), runId = ref(''), cron = ref({ times: [] as number[], error: '' }), baseline = ref('');
const empty = (): AutomationInput => ({ name: '', description: '', targets: { host_ids: [], group_ids: [], tags: [] }, variables: [], steps: [{ kind: 'run', config: { command: 'systemctl is-active nginx' } }], schedule: null, missed_run_policy: 'skip', concurrency: 2, stop_on_error: true, notify: 'errors', enabled: true });
const draft = ref<AutomationInput>(empty());
baseline.value = JSON.stringify(draft.value);
const tags = computed(() => [...new Set(s.hosts.flatMap(h => h.tags))]), dirty = computed(() => JSON.stringify(draft.value) !== baseline.value);
const activeHosts = computed<RunHost[]>(() => Object.values(o.runHosts[runId.value] || {}));
const runStatus = computed(() => o.finished[runId.value]?.status || runs.value.find(r => r.id === runId.value)?.status || 'running');
let cronTicket = 0;
function edit(item?: Automation) { selected.value = item?.id || ''; draft.value = item ? Object.fromEntries(Object.keys(empty()).map(key => [key, JSON.parse(JSON.stringify(item[key as keyof Automation]))])) as unknown as AutomationInput : empty(); baseline.value = JSON.stringify(draft.value); tab.value = 'editor'; preview.value = undefined; }
/** Both navigation surfaces enter through the same unsaved-change guard. */
let selectionOpener: HTMLElement | null = null;
function select(id: string) {
    if (busy.value || (id && id === selected.value)) return;
    if (dirty.value) {
        selectionOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
        pendingSelection.value = id;
    }
    else edit(items.value.find(item => item.id === id));
}
function selectFromDropdown(event: Event) {
    const input = event.target as globalThis.HTMLSelectElement;
    select(input.value);
    input.value = selected.value;
}
function closeSelection() {
    pendingSelection.value = undefined;
    const opener = selectionOpener;
    selectionOpener = null;
    void nextTick(() => { if (opener?.isConnected) opener.focus(); });
}
function discardAndSelect() {
    const id = pendingSelection.value;
    edit(items.value.find(item => item.id === id));
    closeSelection();
}
defineExpose({ items, selected, select, busy });
async function load() { items.value = await automations.list(); if (!selected.value && items.value[0])
    edit(items.value[0]); }
async function save() { busy.value = true; try {
    const result = await automations.save(selected.value || null, { ...draft.value, schedule: draft.value.schedule?.trim() || null });
    items.value = await automations.list();
    edit(result);
    s.notify(t('app.saved'));
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
async function simulate(mode: 'simulation' | 'confirm' = 'simulation') { busy.value = true; try {
    const values = mode === 'confirm' ? variableValues.value : Object.fromEntries(draft.value.variables.map(v => [v.name, v.default]));
    preview.value = await automations.preview(draft.value.targets, draft.value.steps, values, draft.value.schedule || null);
    previewMode.value = mode;
    showVariables.value = false;
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
function prepareRun() { variableValues.value = Object.fromEntries(draft.value.variables.map(v => [v.name, v.default])); if (draft.value.variables.some(v => v.prompt))
    showVariables.value = true;
else
    void simulate('confirm'); }
async function execute() { if (!selected.value || !preview.value?.hosts.length)
    return; busy.value = true; try {
    runId.value = await automations.run(selected.value, variableValues.value);
    preview.value = undefined;
    await loadRuns();
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
async function loadRuns() { runs.value = await automations.runs(null, 100); }
async function showRun(run: AutomationRun) { runId.value = run.id; await s.run(async () => { const hosts = await automations.runHosts(run.id); const target = o.runHosts[run.id] ??= {}; for (const host of hosts)
    target[host.host_id] = host; }); }
async function remove() { await s.run(async () => { await automations.remove(selected.value); deleting.value = false; selected.value = ''; items.value = await automations.list(); edit(items.value[0]); }); }
watch(() => draft.value.schedule, async (expr) => { const ticket = ++cronTicket; cron.value = { times: [], error: '' }; try {
    const result = await cronResult(expr || '', automations.cronPreview);
    if (ticket === cronTicket)
        cron.value = result;
}
catch (e) {
    if (ticket === cronTicket)
        s.error(e);
} }, { immediate: true });
watch(tab, async (value) => { if (value === 'history')
    await s.run(loadRuns); });
watch(() => o.finished[runId.value], () => s.run(loadRuns));
onMounted(() => s.run(load));
</script>
<template>
  <section class="page-scroll automations-view">
    <header class="view-header">
      <div>
        <h1>
          {{ t('modules.automations') }}
        </h1>
        <p>{{ t('automations.subtitle') }}</p>
      </div>
      <div class="actions">
        <UiButton :label="t('snippets.title')" @click="snippetManager=true">
          <Code :size="16" />
          {{ t('snippets.title') }}
        </UiButton>
        <UiButton :label="t('automations.new')" :disabled="busy" @click="select('')">
          <Plus :size="17" />
          {{ t('automations.new') }}
        </UiButton>
      </div>
    </header>
    <div class="section-heading automation-select">
      <label v-if="navigation.collapsed" class="field grow">
        <span class="sr-only">{{ t('automations.flow') }}</span>
        <span class="select-control"><select :value="selected" :disabled="busy" @change="selectFromDropdown">
          <option value="">{{ t('automations.new') }}</option>
          <option v-for="item in items" :key="item.id" :value="item.id">{{ item.name }}</option>
        </select></span>
      </label>
      <div class="segmented" role="tablist" :aria-label="t('modules.automations')">
        <button v-for="value in ['editor','history']" :key="value" role="tab" :aria-selected="tab===value" :class="{selected:tab===value}" @click="tab=value">{{ t(`automations.${value}`) }}</button>
      </div>
    </div>
    <form v-if="tab==='editor'" id="automation-form" @submit.prevent="save">
      <header class="section-heading mt">
        <h2>{{ draft.name||t('automations.new') }}</h2>
        <div class="actions">
          <UiButton :label="t(selected ? 'app.save' : 'app.create')" :loading="busy" type="submit" :disabled="!!cron.error || !draft.steps.length">
            <Save :size="16" />
            {{ t(selected ? 'app.save' : 'app.create') }}
          </UiButton>
          <UiButton :label="t('automations.simulate')" :disabled="!draft.steps.length || !!cron.error || busy" @click="simulate()">
            <Play :size="16" />
            {{ t('automations.simulate') }}
          </UiButton>
          <UiButton primary :label="t('automations.run')" :disabled="!selected || dirty || !!cron.error || busy" @click="prepareRun">
            <Play :size="16" />
            {{ t('automations.run') }}
          </UiButton>
        </div>
      </header>
      <p v-if="dirty" class="muted">{{ t('automations.saveBeforeRun') }}</p>
      <div class="form-grid mt">
        <label class="field">
          <span>{{ t('app.name') }}</span>
          <input v-model="draft.name" required />
        </label>
        <label class="field">
          <span>{{ t('automations.description') }}</span>
          <input v-model="draft.description" />
        </label>
      </div>
      <div class="automation-layout mt">
        <section class="card">
          <StepsEditor v-model="draft.steps" />
        </section>
        <aside class="card stack">
          <section>
            <h2>{{ t('automations.targets') }}</h2>
            <div class="target-groups">
              <fieldset>
                <legend>{{ t('hosts.title') }}</legend>
                <label v-for="host in s.hosts" :key="host.id" class="check">
                  <input v-model="draft.targets.host_ids" type="checkbox" :value="host.id" />
                  {{ host.name }}
                </label>
              </fieldset>
              <fieldset>
                <legend>{{ t('hosts.groups') }}</legend>
                <label v-for="group in s.groups" :key="group.id" class="check">
                  <input v-model="draft.targets.group_ids" type="checkbox" :value="group.id" />
                  {{ group.name }}
                </label>
              </fieldset>
              <fieldset>
                <legend>{{ t('hosts.tags') }}</legend>
                <label v-for="tag in tags" :key="tag" class="check">
                  <input v-model="draft.targets.tags" type="checkbox" :value="tag" />
                  {{ tag }}
                </label>
              </fieldset>
            </div>
          </section>
          <section class="detail-section">
            <h3>
              <Clock :size="17" />
              {{ t('automations.schedule') }}
            </h3>
            <label class="field">
              <span>{{ t('automations.cron') }}</span>
              <input v-model="draft.schedule" class="mono" placeholder="0 2 * * *" :aria-invalid="!!cron.error" />
            </label>
            <p v-if="cron.error" class="danger-text mt" role="alert">{{ t('errors.invalid_cron') }}</p>
            <div v-else-if="cron.times.length" class="cron-preview">
              <strong>{{ t('automations.nextRuns') }}</strong>
              <div v-for="time in cron.times" :key="time">{{ formatDate(time) }}</div>
            </div>
            <p class="muted mt">{{ t('automations.openNote') }}</p>
            <label class="field">
              <span>{{ t('automations.missedPolicy') }}</span>
              <span class="select-control"><select v-model="draft.missed_run_policy">
                <option value="skip">{{ t('automations.skip') }}</option>
                <option value="run_once">{{ t('automations.run_once') }}</option>
              </select></span>
            </label>
          </section>
          <div class="form-grid">
            <label class="field">
              <span>{{ t('automations.concurrency') }}</span>
              <input v-model.number="draft.concurrency" type="number" min="1" max="64" required />
            </label>
            <label class="field">
              <span>{{ t('automations.notify') }}</span>
              <span class="select-control"><select v-model="draft.notify">
                <option v-for="value in ['always','errors','never']" :key="value" :value="value">{{ t(`automations.${value}`) }}</option>
              </select></span>
            </label>
            <label class="check full">
              <input v-model="draft.stop_on_error" type="checkbox" />
              {{ t('automations.stopOnError') }}
            </label>
            <label class="check full">
              <input v-model="draft.enabled" type="checkbox" />
              {{ t('monitoring.enabled') }}
            </label>
          </div>
        </aside>
      </div>
      <section class="card mt">
        <VariablesEditor v-model="draft.variables" />
      </section>
      <UiButton v-if="selected" class="mt" danger :label="t('app.delete')" @click="deleting=true" />
    </form>
    <section v-else class="card mt table-frame">
      <table>
        <thead>
          <tr>
            <th>{{ t('automations.flow') }}</th>
            <th>{{ t('automations.trigger') }}</th>
            <th>{{ t('sftp.state') }}</th>
            <th>{{ t('automations.started') }}</th>
            <th>{{ t('automations.finished') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="run in runs" :key="run.id" :class="{selected:run.id===runId}">
            <td>
              <button class="plain text-link" @click="showRun(run)">{{ items.find(item=>item.id===run.automation_id)?.name||run.automation_id }}</button>
            </td>
            <td>{{ t(`automations.trigger_${run.trigger_kind}`) }}</td>
            <td>
              <CheckState :status="run.status" />
            </td>
            <td>{{ formatDate(run.started_at) }}</td>
            <td>{{ formatDate(run.finished_at) }}</td>
          </tr>
        </tbody>
      </table>
      <p v-if="!runs.length" class="empty-inline">{{ t('app.empty') }}</p>
    </section>
    <section v-if="runId" class="card run-view mt">
      <header class="section-heading">
        <h2>
          <ActivityIcon :size="22" />
          {{ t('automations.liveRun') }}
        </h2>
        <div class="actions">
          <CheckState :status="runStatus" />
          <UiButton v-if="runStatus==='running'" :label="t('app.cancel')" @click="s.run(()=>automations.cancel(runId))" />
        </div>
      </header>
      <div class="run-hosts">
        <article v-for="host in activeHosts" :key="host.host_id" class="run-host">
          <header class="section-heading">
            <strong>{{ host.host_name }}</strong>
            <CheckState :status="host.status" />
            <small v-if="host.exit_code!=null">{{ t('automations.exitCode',{code:host.exit_code}) }}</small>
          </header>
          <pre class="run-output" tabindex="0">{{ host.output||t('automations.waitingOutput') }}</pre>
        </article>
        <p v-if="!activeHosts.length" class="muted">
          <Info :size="16" />
          {{ t(runStatus==='missed'?'automations.missedHint':'automations.waitingOutput') }}
        </p>
      </div>
    </section>
    <Modal v-if="preview" :title="t(previewMode==='confirm'?'automations.confirmRun':'automations.simulation')" wide @close="!busy && (preview=undefined)">
      <h3>{{ t('automations.finalHosts',{count:preview.hosts.length}) }}</h3>
      <ul>
        <li v-for="host in preview.hosts" :key="host.host_id">
          <strong>{{ host.name }}</strong>
          ·
          <span class="mono">{{ host.address }}</span>
        </li>
      </ul>
      <h3>{{ t('automations.steps') }}</h3>
      <ol class="preview-steps">
        <li v-for="(step,i) in preview.steps" :key="i">
          <pre class="mono">{{ step }}</pre>
        </li>
      </ol>
      <p v-if="!preview.hosts.length" class="callout warning">{{ t('errors.no_targets') }}</p>
      <template #footer>
        <UiButton :label="t(previewMode==='confirm'?'app.cancel':'app.close')" @click="preview=undefined" />
        <UiButton v-if="previewMode==='confirm'" primary :label="t('automations.run')" :disabled="!preview.hosts.length" :loading="busy" @click="execute" />
      </template>
    </Modal>
    <Modal v-if="showVariables" :title="t('automations.runVariables')" @close="showVariables=false">
      <form id="run-variables" class="stack" @submit.prevent="simulate('confirm')">
        <label v-for="variable in draft.variables.filter(v=>v.prompt)" :key="variable.name" class="field">
          <span>{{ variable.name }}</span>
          <input v-model="variableValues[variable.name]" />
        </label>
      </form>
      <template #footer>
        <UiButton :label="t('app.cancel')" @click="showVariables=false" />
        <UiButton primary :label="t('app.continue')" type="submit" form="run-variables" :loading="busy" />
      </template>
    </Modal>
    <Modal v-if="deleting" :title="t('app.deleteNamed',{name:draft.name})" @close="deleting=false">
      <p>{{ t('app.deleteWarning') }}</p>
      <template #footer>
        <UiButton :label="t('app.cancel')" @click="deleting=false" />
        <UiButton danger :label="t('app.delete')" @click="remove" />
      </template>
    </Modal>
    <Modal v-if="pendingSelection !== undefined" :title="t('automations.unsavedTitle')" @close="closeSelection">
      <p>{{ t('automations.unsavedWarning') }}</p>
      <template #footer>
        <UiButton :label="t('app.cancel')" @click="closeSelection" />
        <UiButton danger :label="t('automations.discardChanges')" @click="discardAndSelect" />
      </template>
    </Modal>
    <SnippetsManager v-if="snippetManager" @close="snippetManager=false" />
  </section>
</template>
