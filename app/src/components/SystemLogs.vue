<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { FileText, Star, X, ShieldCheck } from 'lucide-vue-next';
import { system } from '../api';
import type { LogFavorite, LogFavoriteInput, LogSource } from '../bindings';
import { useSystem } from '../stores/system';
import { useWorkspace } from '../stores/workspace';
import { validLogPath, validUnitName, validContainerName } from '../utils/system';
import { uiId } from '../utils/ui';
import UiButton from './UiButton.vue';
import Modal from './Modal.vue';
import LogViewer from './LogViewer.vue';
const props = defineProps<{ hostId: string }>(), { t } = useI18n(), state = useSystem(), workspace = useWorkspace();
const kind = ref<LogSource['kind']>('journal'), unit = ref(''), priority = ref<number | null>(null), path = ref(''), container = ref('');
const sudoByKind = ref({ journal: false, file: false, docker: false });
const favorites = ref<LogFavorite[]>([]), busy = ref(false), favoriteError = ref('');
const panels = ref<{ id: string; source: LogSource }[]>([]);
const editing = ref<{ original?: LogFavorite; input: LogFavoriteInput }>(), deleting = ref<LogFavorite>();
const valid = computed(() => kind.value === 'journal' ? (!unit.value.trim() || validUnitName(unit.value.trim())) : kind.value === 'file' ? validLogPath(path.value) : validContainerName(container.value.trim()));
const source = computed<LogSource>(() => kind.value === 'journal' ? { kind: 'journal', unit: unit.value.trim() || null, priority: priority.value, sudo: sudoByKind.value.journal } : kind.value === 'file' ? { kind: 'file', path: path.value.trim(), sudo: sudoByKind.value.file } : { kind: 'docker', container: container.value.trim(), sudo: sudoByKind.value.docker });
const hostName = computed(() => workspace.hosts.find(h => h.id === props.hostId)?.name || props.hostId);
let disposed = false;
function sourceName(value: LogSource) { return value.kind === 'journal' ? `${value.unit || t('system.wholeSystem')}${value.priority === null ? '' : ` · ${t(`system.priorities.${value.priority}`)}`}` : value.kind === 'file' ? value.path : value.container; }
function addSource(value: LogSource) { panels.value.push({ id: uiId(), source: { ...value } }); }
function openSource() { if (valid.value) addSource(source.value); }
async function loadFavorites() { try { const result = await system.logFavorites(props.hostId); if (!disposed) favorites.value = result; } catch (e) { if (!disposed) workspace.error(e); } }
function editFavorite(favorite?: LogFavorite) { favoriteError.value = ''; editing.value = { original: favorite && { ...favorite }, input: favorite ? { label: favorite.label, path: favorite.path, sudo: favorite.sudo } : { label: '', path: path.value, sudo: sudoByKind.value.file } }; }
async function saveFavorite() {
  const edit = editing.value; if (!edit || busy.value || !validLogPath(edit.input.path) || !edit.input.label.trim()) return;
  const input = { ...edit.input, path: edit.input.path.trim(), label: edit.input.label.trim() };
  if (edit.original && favorites.value.some(f => f.id !== edit.original!.id && f.path === input.path)) { favoriteError.value = t('system.favoriteConflict'); return; }
  busy.value = true;
  try {
    await system.saveLogFavorite(props.hostId, input);
    if (edit.original && edit.original.path !== input.path) await system.deleteLogFavorite(edit.original.id);
    if (!disposed) { editing.value = undefined; await loadFavorites(); }
  } catch (e) { if (!disposed) workspace.error(e); }
  finally { busy.value = false; }
}
async function deleteFavorite() {
  const favorite = deleting.value; if (!favorite || busy.value) return;
  busy.value = true;
  try { await system.deleteLogFavorite(favorite.id); if (!disposed) { deleting.value = undefined; await loadFavorites(); } }
  catch (e) { if (!disposed) workspace.error(e); }
  finally { busy.value = false; }
}
function openFavorite(favorite: LogFavorite) { kind.value = 'file'; path.value = favorite.path; sudoByKind.value.file = favorite.sudo; addSource({ kind: 'file', path: favorite.path, sudo: favorite.sudo }); }
watch(() => state.requestedJournal, request => {
  if (request?.hostId !== props.hostId) return;
  kind.value = 'journal'; unit.value = request.unit || ''; priority.value = null;
  addSource({ kind: 'journal', unit: request.unit, priority: null, sudo: sudoByKind.value.journal }); state.requestedJournal = undefined;
}, { immediate: true });
void loadFavorites();
onBeforeUnmount(() => { disposed = true; });
</script>
<template>
  <section class="system-logs">
    <form class="system-source-picker card" @submit.prevent="openSource">
      <div class="system-source-fields">
<label class="field"><span>{{ t('system.source') }}</span><span class="select-control"><select v-model="kind"><option value="journal">{{ t('system.journal') }}</option><option value="file">{{ t('system.file') }}</option><option value="docker">{{ t('system.docker') }}</option></select></span></label>
        <template v-if="kind === 'journal'"><label class="field grow"><span>{{ t('system.unit') }}</span><input v-model="unit" :placeholder="t('system.wholeSystem')" /></label><label class="field"><span>{{ t('system.priority') }}</span><span class="select-control"><select v-model="priority" aria-describedby="journal-priority-help"><option :value="null">{{ t('system.allPriorities') }}</option><option v-for="n in 8" :key="n" :value="n - 1">{{ t(`system.priorities.${n - 1}`) }}</option></select></span></label></template>
        <label v-else-if="kind === 'file'" class="field grow"><span>{{ t('system.path') }}</span><input v-model="path" placeholder="/var/log/nginx/error.log" /></label><label v-else class="field grow"><span>{{ t('system.container') }}</span><input v-model="container" /></label>
      </div>
      <p v-if="kind === 'journal'" id="journal-priority-help" class="muted system-priority-help">{{ t('system.priorityHelp') }}</p>
      <div class="actions"><label class="check"><input v-model="sudoByKind[kind]" type="checkbox" />{{ t('system.sudo') }}</label><span class="grow" /><UiButton v-if="kind === 'file'" :label="t('system.addFavorite')" :disabled="busy" @click="editFavorite()" /><UiButton primary :label="t('system.openSource')" type="submit" :disabled="!valid" /></div>
    </form>
    <section v-if="kind === 'file'" class="system-favorites" :aria-label="t('system.favorites')"><h2><Star :size="18" />{{ t('system.favorites') }}</h2><p v-if="!favorites.length" class="muted">{{ t('system.noFavorites') }}</p><article v-for="favorite in favorites" :key="favorite.id" class="system-favorite"><div><strong>{{ favorite.label || favorite.path }}</strong><p class="mono">{{ favorite.path }}</p><span v-if="favorite.sudo" class="chip"><ShieldCheck :size="13" />{{ t('system.sourceSudo') }}</span></div><div class="actions"><UiButton :label="t('system.open', { name: favorite.label || favorite.path })" @click="openFavorite(favorite)" /><UiButton :label="t('system.edit', { name: favorite.label || favorite.path })" :disabled="busy" @click="editFavorite(favorite)" /><UiButton :label="t('system.remove', { name: favorite.label || favorite.path })" :disabled="busy" @click="deleting = favorite" /></div></article></section>
    <h2 class="system-panels-title"><FileText :size="18" />{{ t('system.panels') }}<span class="count">{{ panels.length }}</span></h2>
    <p v-if="!panels.length" class="empty-inline">{{ t('system.noPanels') }}</p>
    <section v-for="panel in panels" :key="panel.id" class="system-log-panel" :aria-label="t('system.panelName', { host: hostName, name: sourceName(panel.source) })"><header><h3>{{ t('system.panelName', { host: hostName, name: sourceName(panel.source) }) }}</h3><span v-if="panel.source.sudo" class="chip"><ShieldCheck :size="13" />{{ t('system.sourceSudo') }}</span><span class="grow" /><button class="plain" :aria-label="t('system.closePanel', { name: sourceName(panel.source) })" @click="panels = panels.filter(p => p.id !== panel.id)"><X :size="18" /></button></header><LogViewer :hostId="hostId" :source="panel.source" /></section>
    <Modal v-if="editing" :title="t(editing.original ? 'system.editFavorite' : 'system.addFavorite')" :blocking="busy" @close="editing = undefined"><form id="system-favorite-form" class="stack" @submit.prevent="saveFavorite"><label class="field"><span>{{ t('system.favoriteName') }}</span><input v-model="editing.input.label" required :disabled="busy" /></label><label class="field"><span>{{ t('system.path') }}</span><input v-model="editing.input.path" required :disabled="busy" /></label><label class="check"><input v-model="editing.input.sudo" type="checkbox" :disabled="busy" />{{ t('system.sudo') }}</label><p v-if="favoriteError" class="callout warning" role="alert">{{ favoriteError }}</p></form><template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="editing = undefined" /><UiButton primary :label="t(editing.original ? 'app.save' : 'app.add')" type="submit" form="system-favorite-form" :disabled="!validLogPath(editing.input.path) || !editing.input.label.trim()" :loading="busy" /></template></Modal>
    <Modal v-if="deleting" :title="t('system.deleteFavorite')" :blocking="busy" @close="deleting = undefined"><p>{{ t('system.favoriteDeleteWarning', { name: deleting.label || deleting.path }) }}</p><template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="deleting = undefined" /><UiButton danger :label="t('app.delete')" :loading="busy" @click="deleteFavorite" /></template></Modal>
  </section>
</template>
