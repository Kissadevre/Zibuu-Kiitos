<script setup lang="ts">
import { formatNumber } from '../utils/locale';
import { computed, defineAsyncComponent, onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Save, Search, WrapText, ShieldCheck } from 'lucide-vue-next';
import { editor, isBackendError, type EditorFile, type EditorConflict, type ValidationResult } from '../api';
import { useWorkspace, type WorkspaceTab } from '../stores/workspace';
import { useSudo } from '../stores/sudo';
import { useEditorSettings } from '../stores/editorSettings';
import { toLf, toFileText, languageFor, validationFor, localValidation } from '../utils/editor';
import Modal from '../components/Modal.vue';
import UiButton from '../components/UiButton.vue';
const CodeEditor = defineAsyncComponent(() => import('../components/CodeEditor.vue'));
const EditorDiff = defineAsyncComponent(() => import('../components/EditorDiff.vue'));
const props = defineProps<{ tab: WorkspaceTab; active: boolean }>();
const s = useWorkspace(), sudo = useSudo(), settings = useEditorSettings(), { t } = useI18n();
const file = ref<EditorFile>(), text = ref(''), baseline = ref(''), busy = ref(false), wrap = ref(false), failure = ref('');
const code = ref<InstanceType<typeof CodeEditor>>(), conflict = ref<EditorConflict>(), result = ref<ValidationResult>(), backupPath = ref<string | null>(null);
const dialog = ref<'' | 'large' | 'openSudo' | 'saveSudo' | 'localValidation' | 'restore'>(''), largeSize = ref(0), localError = ref('');
const endpoint = props.tab.endpointId!, path = props.tab.path!;
const kind = endpoint === 'local' ? undefined : validationFor(path), dirty = computed(() => text.value !== baseline.value);
let allowLarge = false, disposed = false, openSudo = false;
let pendingSave = { force: false, sudo: false };
watch(dirty, value => { const tab = s.tabs.find(tab => tab.id === props.tab.id); if (tab) tab.dirty = value; });
// A save that finished while this view was unmounted (lock and unlock)
// updated the tab: adopt its file and baseline.
watch(() => props.tab.editorState?.file.hash, hash => {
  const kept = props.tab.editorState;
  if (!kept || !hash || !file.value || hash === file.value.hash) return;
  // Whether this view has edits of its own, judged before the new baseline.
  const ownEdits = text.value !== baseline.value;
  file.value = kept.file; baseline.value = kept.baseline;
  if (kept.backupPath !== undefined) backupPath.value = kept.backupPath;
  // A restore or save that finished elsewhere leaves a clean tab: show its
  // text, unless this view has edits (they stay, compared with the new baseline).
  if (!ownEdits) text.value = kept.text;
});
// Kept in the tab so a lock (which unmounts this view) loses no unsaved text.
watch([file, text, baseline, backupPath], () => { const tab = s.tabs.find(tab => tab.id === props.tab.id); if (tab && file.value) tab.editorState = { file: file.value, text: text.value, baseline: baseline.value, backupPath: backupPath.value }; });
function accept(value: EditorFile) { file.value = value; text.value = toLf(value.content); baseline.value = text.value; failure.value = ''; }
function report(e: unknown) { if (!disposed && !(isBackendError(e) && e.code === 'cancelled')) s.error(e); }
async function open(useSudo = false) {
  if (busy.value) return;
  busy.value = true; failure.value = ''; dialog.value = ''; openSudo = useSudo;
  try {
    const value = await sudo.run(endpoint, () => editor.open(endpoint, path, useSudo, allowLarge));
    if (!disposed) { accept(value); result.value = undefined; backupPath.value = null; conflict.value = undefined; }
  } catch (e) {
    if (disposed) return;
    if (isBackendError(e) && e.code === 'large_file') { largeSize.value = Number(e.detail) / 1024 / 1024; dialog.value = 'large'; }
    else if (isBackendError(e) && e.code === 'permission_denied' && endpoint !== 'local' && !useSudo) dialog.value = 'openSudo';
    else { failure.value = isBackendError(e) ? e.code : 'io'; report(e); }
  } finally { busy.value = false; }
}
function openLarge() { allowLarge = true; void open(openSudo); }
async function save(force = false, useSudo = file.value?.sudo || false, skipValidation = false) {
  if (!file.value || file.value.read_only_reason || busy.value) return;
  // Nothing to write: saving again would overwrite the last good .bak.
  if (!dirty.value && !force) return;
  // Remembered for a conflict retry ("Sobrescribir" keeps the chosen mode).
  pendingSave = { force, sudo: useSudo };
  busy.value = true;
  const snapshot = text.value;
  try {
    if (!skipValidation) {
      const warning = await localValidation(path, snapshot);
      if (disposed) return;
      if (warning) { pendingSave = { force, sudo: useSudo }; localError.value = warning; dialog.value = 'localValidation'; return; }
    }
    dialog.value = '';
    const outcome = await sudo.run(endpoint, () => editor.save(endpoint, path, toFileText(snapshot, file.value!.line_ending), file.value!.hash, { backup: settings.backup, sudo: useSudo, force }, file.value!.destination));
    if (disposed) {
      // Unmounted meanwhile (vault locked): keep the new baseline in the tab.
      const tab = s.tabs.find(tab => tab.id === props.tab.id);
      if (outcome.saved && tab?.editorState) { tab.editorState = { ...tab.editorState, file: { ...outcome.saved, content: snapshot }, baseline: snapshot, backupPath: outcome.backup_path }; tab.dirty = tab.editorState.text !== snapshot; }
      return;
    }
    if (outcome.conflict) { conflict.value = outcome.conflict; return; }
    if (outcome.saved) {
      file.value = outcome.saved; baseline.value = snapshot; backupPath.value = outcome.backup_path;
      conflict.value = undefined; result.value = undefined; s.notify(t(outcome.backup_skipped ? 'editor.savedNoBackup' : 'editor.saved'));
    }
  } catch (e) {
    if (isBackendError(e) && e.code === 'permission_denied' && endpoint !== 'local' && !useSudo) { pendingSave = { force, sudo: true }; dialog.value = 'saveSudo'; }
    else report(e);
  } finally { busy.value = false; }
}
async function validate() {
  if (!kind || !file.value || busy.value) return;
  busy.value = true;
  try { const value = await sudo.run(endpoint, () => editor.validate(endpoint, path, kind, file.value!.sudo)); if (!disposed) result.value = value; }
  catch (e) { report(e); } finally { busy.value = false; }
}
async function restore() {
  if (!file.value || busy.value) return;
  busy.value = true;
  try { const value = await sudo.run(endpoint, () => editor.restoreBackup(endpoint, path, file.value!.sudo, file.value!.hash, file.value!.destination)); if (!disposed) { accept(value); backupPath.value = null; result.value = undefined; dialog.value = ''; s.notify(t('editor.restored')); } else { const tab = s.tabs.find(tab => tab.id === props.tab.id); if (tab) { const restored = toLf(value.content); const kept = tab.editorState; const edited = !!kept && kept.text !== kept.baseline; tab.editorState = { file: value, text: edited ? kept!.text : restored, baseline: restored, backupPath: null }; tab.dirty = edited && kept!.text !== restored; } } }
  catch (e) { report(e); } finally { busy.value = false; }
}
function keyboard(e: KeyboardEvent) {
  if (!props.active || e.defaultPrevented || !s.vault.unlocked || sudo.current || conflict.value || dialog.value || s.pendingCloseId || s.quitRequested) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') { e.preventDefault(); void save(); }
}
function beforeUnload(e: Event) { if (dirty.value) e.preventDefault(); }
onMounted(() => { const kept = props.tab.editorState; if (kept) { file.value = kept.file; text.value = kept.text; baseline.value = kept.baseline; backupPath.value = kept.backupPath ?? null; } else void open(); window.addEventListener('keydown', keyboard); window.addEventListener('beforeunload', beforeUnload); });
onBeforeUnmount(() => { disposed = true; window.removeEventListener('keydown', keyboard); window.removeEventListener('beforeunload', beforeUnload); });
</script>
<template>
  <section class="editor-view" :aria-label="t('editor.title')" :aria-busy="busy">
    <header class="view-header editor-heading"><div class="grow"><h1>{{ tab.title }}</h1><p class="mono muted">{{ endpoint === 'local' ? t('sftp.local') : s.hosts.find(h => h.id === endpoint)?.name || endpoint }} · {{ path }}</p></div><span v-if="file?.sudo" class="chip"><ShieldCheck :size="14" />sudo</span></header>
    <div class="editor-toolbar">
      <UiButton primary :label="t('app.save')" :disabled="!file || !!file.read_only_reason || busy || !dirty" @click="save()"><Save :size="16" />{{ t('app.save') }}<kbd>⌘/Ctrl S</kbd></UiButton>
      <UiButton v-if="endpoint !== 'local' && file && !file.sudo" :label="t('editor.saveSudo')" :title="t('editor.saveSudoHint')" :disabled="!!file.read_only_reason || busy || !dirty" @click="save(false, true)">{{ t('editor.saveSudo') }}</UiButton>
      <UiButton :label="t('editor.search')" :disabled="!file" @click="code?.search()"><Search :size="16" />{{ t('editor.search') }}</UiButton>
      <UiButton :label="t('editor.goToLine')" :disabled="!file" @click="code?.goToLine()" />
      <button class="plain wrap-toggle" :aria-pressed="wrap" @click="wrap = !wrap"><WrapText :size="17" />{{ t('editor.wrap') }}</button>
      <span class="grow" /><UiButton v-if="kind" :label="t('editor.validate')" :disabled="!file || busy || dirty" @click="validate" />
    </div>
    <p v-if="file?.read_only_reason" class="callout warning" role="status">{{ t('editor.notUtf8') }}</p>
    <p v-if="failure" class="callout warning" role="alert">{{ t(`errors.${failure}`) }}<UiButton :label="t('app.retry')" :disabled="busy" @click="open()" /></p>
    <p v-if="!file && !failure" class="empty-inline">{{ t(busy ? 'app.loading' : 'editor.openCancelled') }}</p>
    <CodeEditor v-if="file" ref="code" v-model="text" :path="path" :readonly="!!file.read_only_reason || busy || !!conflict || !!dialog" :wrap="wrap" :active="active" @save="save()" />
    <section v-if="result" class="editor-validation" :class="result.ok ? 'success-text' : 'danger-text'" role="status"><strong>{{ t(result.ok ? 'editor.validationOk' : 'editor.validationFailed') }}</strong><pre>{{ result.output }}</pre><UiButton v-if="!result.ok && backupPath" :label="t('editor.restore')" :disabled="busy" @click="dialog = 'restore'" /></section>
    <footer v-else-if="file && kind && !dirty" class="editor-suggestion"><ShieldCheck :size="16" /><span>{{ t('editor.suggestValidation') }}</span><button class="plain text-link" :disabled="busy" @click="validate">{{ t('editor.validate') }}</button></footer>
    <footer class="editor-status"><span>{{ languageFor(path) }}</span><span>{{ file?.line_ending?.toUpperCase() || 'LF' }} · {{ file?.read_only_reason === 'not_utf8' ? t('editor.encodingOther') : 'UTF-8' }}</span><span>{{ t(dirty ? 'editor.unsaved' : 'editor.clean') }}</span></footer>
    <Modal v-if="conflict" :title="t('editor.conflict')" wide :blocking="busy" @close="conflict = undefined">
      <p>{{ t('editor.conflictDescription') }}</p><EditorDiff :key="conflict.hash" :remote="toLf(conflict.content)" :local="text" />
      <template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="conflict = undefined" /><UiButton :label="t('editor.reload')" :disabled="busy" @click="open(file?.sudo)" /><UiButton danger :label="t('editor.overwrite')" :loading="busy" @click="save(true, pendingSave.sudo)" /></template>
    </Modal>
    <Modal v-if="dialog" :title="t(`editor.dialogs.${dialog}`)" :blocking="busy" @close="dialog = ''">
      <p v-if="dialog === 'large'">{{ t('editor.largeDescription', { size: formatNumber(largeSize, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) }) }}</p>
      <template v-else-if="dialog === 'localValidation'">
<p>{{ t('editor.localWarning') }}</p><pre class="validation-output">{{ localError }}</pre>
</template>
      <p v-else>{{ t(`editor.descriptions.${dialog}`) }}</p>
      <template #footer>
<UiButton :label="t('app.cancel')" :disabled="busy" @click="dialog = ''" />
        <UiButton v-if="dialog === 'large'" primary :label="t('editor.openAnyway')" @click="openLarge" />
        <UiButton v-else-if="dialog === 'openSudo'" primary :label="t('editor.openSudo')" @click="open(true)" />
        <UiButton v-else-if="dialog === 'saveSudo'" primary :label="t('editor.saveSudo')" @click="save(pendingSave.force, true, true)" />
        <UiButton v-else-if="dialog === 'localValidation'" danger :label="t('editor.saveAnyway')" @click="save(pendingSave.force, pendingSave.sudo, true)" />
        <UiButton v-else-if="dialog === 'restore'" danger :label="t('editor.restore')" :loading="busy" @click="restore" />
      </template>
    </Modal>
  </section>
</template>
