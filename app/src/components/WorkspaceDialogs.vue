<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { useWorkspace } from '../stores/workspace';
import { serializeLayout } from '../utils/workspaceLayout';
import type { SavedWorkspace } from '../bindings';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const props = defineProps<{ available: boolean }>();
const s = useWorkspace(), { t } = useI18n(), name = ref(''), busy = ref(false), replacement = ref<SavedWorkspace | null>(null);
const router = useRouter();
function dismissSession() { s.dismissSession(); void router.replace('/hosts'); }
async function answerSession(restore: boolean) {
  await s.answerSession(restore);
  if (!restore && !s.restoreQuestion) await router.replace('/hosts');
}
const target = computed(() => s.savedWorkspaces.find(w => w.id === s.workspaceAction?.id));
const title = computed(() => replacement.value ? t('workspace.replaceTitle', { name: replacement.value.name }) : t(`workspace.${s.workspaceAction?.kind === 'delete' ? 'deleteTitle' : s.workspaceAction?.kind === 'update' ? 'updateTitle' : s.workspaceAction?.kind === 'rename' ? 'rename' : 'save'}`, { name: target.value?.name }));
const valid = computed(() => name.value.trim().length > 0 && Array.from(name.value.trim()).length <= 80);
watch(() => s.workspaceAction, () => { name.value = target.value?.name || ''; replacement.value = null; });
function close() { if (!busy.value) { s.workspaceAction = null; replacement.value = null; } }
async function submit(replace = false) {
  const action = s.workspaceAction;
  if (!action || busy.value) return;
  if ((action.kind === 'save' || action.kind === 'rename') && !valid.value) return;
  const named = action.kind === 'save' || action.kind === 'rename';
  const duplicate = named && s.savedWorkspaces.find(w => w.id !== target.value?.id && w.name.toLowerCase() === name.value.trim().toLowerCase());
  if (duplicate && !replace) { replacement.value = duplicate; return; }
  busy.value = true;
  try {
    if (action.kind === 'delete' && target.value) await s.deleteWorkspace(target.value.id);
    else {
      const layout = action.kind === 'rename' && target.value ? target.value.layout : serializeLayout(s.tabs, s.activeId);
      await s.saveWorkspace(replacement.value?.id || target.value?.id || null, action.kind === 'update' ? target.value!.name : name.value.trim(), layout);
      if (replacement.value && target.value && target.value.id !== replacement.value.id) await s.deleteWorkspace(target.value.id);
    }
    if (!s.vault.unlocked) return;
    s.notify(t('workspace.' + (action.kind === 'delete' ? 'deleted' : 'saved')));
    s.workspaceAction = null; replacement.value = null;
  } catch (e) { s.error(e); }
  finally { busy.value = false; }
}
</script>
<template>
  <Modal v-if="props.available && s.restoreQuestion" :title="t('workspace.restoreTitle')" :blocking="s.sessionChecking" @close="dismissSession">
    <p>{{ t('workspace.tabCount', { count: s.restoreSummary.tabs }) }} · {{ t('workspace.serverCount', { count: s.restoreSummary.servers }) }}</p>
    <p>{{ t('workspace.restoreHint') }}</p>
    <template #footer>
      <UiButton :label="t('workspace.startFresh')" :disabled="s.sessionChecking" @click="answerSession(false)" />
      <UiButton primary autofocus :label="t('workspace.restore')" :loading="s.sessionChecking" @click="answerSession(true)" />
    </template>
  </Modal>
  <Modal v-else-if="props.available && s.workspaceAction" :title="title" :blocking="busy" @close="close">
    <p v-if="replacement">{{ t('workspace.replaceHint', { name: replacement.name }) }}</p>
    <p v-else-if="s.workspaceAction.kind === 'delete'">{{ t('workspace.deleteHint', { name: target?.name }) }}</p>
    <p v-else-if="s.workspaceAction.kind === 'update'">{{ t('workspace.updateHint', { name: target?.name }) }}</p>
    <form v-else id="workspace-name-form" @submit.prevent="submit()">
      <label class="field"><span>{{ t('workspace.name') }}</span><input v-model="name" autofocus required :aria-describedby="'workspace-name-hint'" /></label>
      <p id="workspace-name-hint" class="muted">{{ t('workspace.nameHint') }}</p>
    </form>
    <template #footer>
      <UiButton :label="t('app.cancel')" :disabled="busy" @click="replacement ? (replacement = null) : close()" />
      <UiButton v-if="replacement" primary :label="t('workspace.replace')" :loading="busy" @click="submit(true)" />
      <UiButton v-else-if="s.workspaceAction.kind === 'delete'" danger :label="t('app.delete')" :loading="busy" @click="submit()" />
      <UiButton v-else primary :label="t(s.workspaceAction.kind === 'update' ? 'workspace.update' : 'app.save')" :disabled="!valid" :loading="busy" @click="submit()" />
    </template>
  </Modal>
</template>
