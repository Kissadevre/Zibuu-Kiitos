<script setup lang="ts">
import EmptyState from "../components/EmptyState.vue";
import { useNavigation } from "../stores/navigation";
const navigation = useNavigation();
import { computed, nextTick, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Container, Layers, Server, Search, RefreshCw, ShieldCheck, Circle, CircleX, Pause, TriangleAlert, X } from 'lucide-vue-next';
import { docker, type DockerAction, type DockerContainer, type LogSource } from '../api';
import { useWorkspace } from '../stores/workspace';
import { useDocker } from '../stores/docker';
import { useSudo } from '../stores/sudo';
import { useDockerOverview } from '../composables/useDockerOverview';
import { groupContainers, formatPercent, barPercent, containerStats, type DockerGroup } from '../utils/docker';
import UiButton from '../components/UiButton.vue';
import Modal from '../components/Modal.vue';
import LogViewer from '../components/LogViewer.vue';
import DockerUpdate from '../components/DockerUpdate.vue';
const { t, te } = useI18n(), workspace = useWorkspace(), state = useDocker(), access = useSudo();
if (!workspace.hosts.some(h => h.id === state.hostId)) state.hostId = workspace.selectedHostId || workspace.hosts[0]?.id || '';
const { overview, samples, loading, error, statsError, elevated, refresh } = useDockerOverview();
const outputPanel = ref<HTMLElement>(), logPanel = ref<HTMLElement>();
const query = ref(''), runningOnly = ref(false), busy = ref(false), logContainer = ref('');
const logSource = computed<LogSource>(() => ({ kind: 'docker', container: logContainer.value, sudo: elevated.value }));
const groups = computed(() => groupContainers(overview.value?.containers || [], query.value, runningOnly.value));
const host = computed(() => workspace.hosts.find(h => h.id === state.hostId));
const running = computed(() => overview.value?.containers.filter(c => c.state === 'running').length || 0);
const projects = computed(() => new Set(overview.value?.containers.map(c => c.compose_project).filter(Boolean)).size);
type Confirmation = { hostId: string; hostName: string; sudo: boolean; name: string; kind: 'container' | 'project' | 'update'; action: DockerAction; directory?: string; files?: string[] };
const confirmation = ref<Confirmation>();
const update = computed(() => state.update);
watch(() => state.update?.status, (status, previous) => { if (previous === 'updating' && status && status !== 'updating') void refresh(); });
watch(update, value => { if (value) void nextTick(() => outputPanel.value?.scrollIntoView({ block: 'nearest' })); });
watch(logContainer, value => { if (value) void nextTick(() => logPanel.value?.scrollIntoView({ block: 'nearest' })); });
function ask(kind: 'container' | 'project', name: string, action: DockerAction) { confirmation.value = { hostId: state.hostId, hostName: host.value?.name || '', sudo: elevated.value, kind, name, action }; }
function askUpdate(group: DockerGroup) {
  if (!group.project || !group.directory) return;
  confirmation.value = { hostId: state.hostId, hostName: host.value?.name || '', sudo: elevated.value, kind: 'update', name: group.project, action: 'restart', directory: group.directory, files: [...group.files] };
}
const confirmTitle = computed(() => {
  const c = confirmation.value; if (!c) return '';
  return t(c.kind === 'update' ? 'docker.updateProject' : c.kind === 'project' ? 'docker.projectAction' : 'docker.containerAction', { name: c.name, action: t(`docker.${c.action}`) });
});
async function execute() {
  const c = confirmation.value; if (!c || busy.value) return;
  if (c.kind === 'update') {
    void state.startUpdate({ hostId: c.hostId, hostName: c.hostName, project: c.name, directory: c.directory!, files: c.files || [], sudo: c.sudo });
    confirmation.value = undefined; return;
  }
  busy.value = true;
  try {
    await access.run(c.hostId, () => c.kind === 'container' ? docker.containerAction(c.hostId, c.name, c.action, c.sudo) : docker.projectAction(c.hostId, c.name, c.action, c.sudo));
    confirmation.value = undefined;
    await refresh();
  } catch (e) { workspace.error(e); }
  finally { busy.value = false; }
}
const actions: DockerAction[] = ['start', 'stop', 'restart'];
const containerActions = (container: DockerContainer): DockerAction[] => ['exited', 'created'].includes(container.state) ? ['start'] : ['running', 'restarting'].includes(container.state) ? ['stop', 'restart'] : [];
const stats = (container: DockerContainer) => containerStats(container, samples.value);
function stateLabel(value: string) { return t(te(`docker.states.${value}`) ? `docker.states.${value}` : 'docker.states.unknown'); }
watch(() => state.hostId, () => { logContainer.value = ''; confirmation.value = undefined; });
</script>
<template>
  <section class="docker-view">
    <header class="view-header docker-heading">
<div><h1>{{ t('docker.title') }}</h1><p>{{ t('docker.subtitle') }}</p></div>
      <div v-if="workspace.hosts.length" class="docker-host-control">
<label v-if="navigation.collapsed" class="field"><span>{{ t('docker.host') }}</span><span class="select-control"><select :value="state.hostId" @change="state.selectHost(($event.target as HTMLSelectElement).value)" :disabled="busy || state.updating"><option value="">{{ t('docker.chooseHost') }}</option><option v-for="item in workspace.hosts" :key="item.id" :value="item.id">{{ item.name }}</option></select></span></label>
        <UiButton :label="t('docker.refresh')" :disabled="loading || busy || !state.hostId" @click="refresh"><RefreshCw :size="16" />{{ t('docker.refresh') }}</UiButton>
</div>
    </header>
    <p v-if="state.updating" class="docker-poll-note" role="status">{{ t('docker.hostSwitchBlocked') }}</p>
    <EmptyState v-if="!workspace.hosts.length" module="docker" :title="t('app.noHosts')"><UiButton primary :label="t('app.openHosts')" @click="workspace.go('hosts')" /></EmptyState>
    <p v-else-if="!state.hostId" class="empty-inline">{{ t('docker.chooseHost') }}</p>
    <p v-else-if="loading" role="status" class="empty-inline">{{ t('app.loading') }}</p>
    <div v-else-if="error" class="callout warning" role="alert"><p>{{ t(`errors.${error}`) }}</p><UiButton :label="t('app.retry')" @click="refresh" /></div>
    <EmptyState v-else-if="overview && !overview.available" module="docker" :title="t('docker.noDocker')" :hint="t('docker.noDockerHelp')" />
    <div v-else-if="overview?.needs_sudo" class="docker-empty"><ShieldCheck :size="40" /><h2>{{ t('docker.denied') }}</h2><p>{{ t('docker.deniedHelp') }}</p><UiButton primary :label="t('docker.useSudo')" @click="state.sudoHosts[state.hostId] = true" /></div>
    <EmptyState v-else-if="overview && !overview.containers.length" module="docker" :title="t('docker.empty')" :hint="t('docker.emptyHelp')" />
    <template v-else-if="overview">
      <div class="docker-summary"><span><Container :size="16" />{{ t('docker.count', { count: overview.containers.length }) }}</span><span class="success-text"><Circle :size="12" fill="currentColor" />{{ t('docker.running', { count: running }) }}</span><span><Layers :size="16" />{{ t('docker.projects', { count: projects }) }}</span><span v-if="elevated" class="chip"><ShieldCheck :size="14" />{{ t('docker.sudoActive') }}</span></div>
      <div class="docker-filters"><label class="search-field grow"><Search :size="17" /><input v-model="query" :aria-label="t('docker.search')" :placeholder="t('docker.search')" /></label><label class="check"><input v-model="runningOnly" type="checkbox" />{{ t('docker.runningOnly') }}</label></div>
      <p class="docker-poll-note">{{ t('docker.polling') }}</p>
      <p v-if="statsError" role="alert" class="callout warning">{{ t('docker.statsUnavailable') }} {{ t(`errors.${statsError}`) }}</p>
      <p v-if="!groups.length" class="empty-inline">{{ t('docker.noMatches') }}</p>
      <section v-for="group in groups" :key="group.project || ''" class="docker-group" :aria-label="group.project || t('docker.standalone')">
        <header class="docker-group-header">
<h2><Layers v-if="group.project" :size="19" /><Container v-else :size="19" />{{ group.project || t('docker.standalone') }}<span class="count">{{ group.containers.length }}</span></h2>
          <div v-if="group.project" class="docker-actions"><UiButton v-for="action in actions" :key="action" :label="t(`docker.${action}`)" :aria-label="t('docker.projectAction', { action: t(`docker.${action}`), name: group.project })" :disabled="busy || state.updating" @click="ask('project', group.project!, action)" /><UiButton v-if="group.directory" :label="t('docker.update')" :disabled="busy || state.updating" @click="askUpdate(group)" /></div>
        </header>
        <article v-for="container in group.containers" :key="container.id" class="docker-container" :aria-label="container.name">
          <div class="docker-container-main">
<div class="docker-container-title"><h3>{{ container.name }}</h3><span class="docker-state" :class="['running', 'exited', 'dead', 'paused', 'restarting'].includes(container.state) ? container.state : ''"><Circle v-if="container.state === 'running'" :size="12" fill="currentColor" /><Pause v-else-if="container.state === 'paused'" :size="13" /><TriangleAlert v-else-if="container.state === 'restarting'" :size="13" /><CircleX v-else :size="13" />{{ stateLabel(container.state) }}</span></div>
            <p class="docker-image"><span class="sr-only">{{ t('docker.image') }}: </span>{{ container.image }}</p><p class="docker-ports"><Server :size="13" /><span><span class="sr-only">{{ t('docker.ports') }}: </span>{{ container.ports || t('docker.noPorts') }}</span></p><p class="docker-status">{{ container.status }}</p>
          </div>
          <div class="docker-metrics">
<div><div class="docker-metric-label"><span>{{ t('docker.cpu') }}</span><strong>{{ formatPercent(stats(container)?.cpu_percent) }}</strong></div><div class="docker-bar" aria-hidden="true"><span :style="{ width: `${barPercent(stats(container)?.cpu_percent)}%` }" /></div></div>
            <div><div class="docker-metric-label"><span>{{ t('docker.memory') }}</span><strong>{{ formatPercent(stats(container)?.mem_percent) }}</strong></div><div class="docker-bar memory" aria-hidden="true"><span :style="{ width: `${barPercent(stats(container)?.mem_percent)}%` }" /></div><small>{{ stats(container)?.mem_usage || '—' }}</small></div>
</div>
          <div class="docker-actions docker-container-actions"><UiButton v-for="action in containerActions(container)" :key="action" :label="t(`docker.${action}`)" :disabled="busy || state.updating" @click="ask('container', container.name, action)" /><UiButton :label="t('docker.logs')" @click="logContainer = container.name" /><UiButton v-if="container.state === 'running'" :label="t('docker.shell')" @click="workspace.openDocker(state.hostId, container.name, elevated)" /></div>
        </article>
      </section>
    </template>
    <div v-if="update" ref="outputPanel"><DockerUpdate /></div>
    <section v-if="logContainer" ref="logPanel" class="docker-log-panel"><header class="docker-panel-header"><h3>{{ t('docker.logsTitle', { name: logContainer }) }}</h3><span class="grow" /><button class="plain" :aria-label="t('docker.closeLogs')" @click="logContainer = ''"><X :size="18" /></button></header><LogViewer :hostId="state.hostId" :source="logSource" /></section>
    <Modal v-if="confirmation" :title="confirmTitle" :blocking="busy" @close="confirmation = undefined">
      <p>{{ t(confirmation.kind === 'update' ? 'docker.confirmUpdate' : confirmation.kind === 'project' ? 'docker.confirmProject' : 'docker.confirmContainer', { name: confirmation.name, host: confirmation.hostName, action: t(`docker.${confirmation.action}`) }) }}</p>
      <template v-if="confirmation.kind === 'update'"><dl class="docker-confirm-paths"><dt>{{ t('docker.directory') }}</dt><dd>{{ confirmation.directory }}</dd><dt>{{ t('docker.files') }}</dt><dd v-if="!confirmation.files?.length">{{ t('docker.defaultFiles') }}</dd><dd v-for="file in confirmation.files" :key="file">{{ file }}</dd></dl></template>
      <template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="confirmation = undefined" /><UiButton primary :label="t('app.confirm')" :loading="busy" @click="execute" /></template>
    </Modal>
  </section>
</template>
