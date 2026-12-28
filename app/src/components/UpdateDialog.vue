<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { updates } from '../api';
import { useOperations } from '../stores/operations';
import { useWorkspace } from '../stores/workspace';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const o = useOperations(), s = useWorkspace(), { t } = useI18n(), busy = ref(false);
async function install() { busy.value = true; try {
    await updates.install();
    o.showUpdate = false;
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
</script>
<template>
  <Modal v-if="o.showUpdate && o.update && s.vault.unlocked && s.settings?.onboarding_done && !s.sessionChecking && !s.restoreQuestion && !s.prompts.length && !s.workspaceAction" :title="t('updates.title')" @close="!busy && (o.showUpdate=false)">
    <p class="update-version">
      {{ o.update.current_version }}
      →
      <strong>{{ o.update.version }}</strong>
    </p>
    <p>{{ t('updates.restartHint') }}</p>
    <pre class="release-notes">{{ o.update.notes || t('updates.noNotes') }}</pre>
    <template #footer>
      <UiButton :label="t('updates.later')" :disabled="busy" @click="o.showUpdate=false" />
      <UiButton primary :label="t('updates.install')" :loading="busy" @click="install" />
    </template>
  </Modal>
</template>
