<script setup lang="ts">
import { ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { app } from '../api';
import type { ConflictPolicy } from '../bindings';
import { useOperations } from '../stores/operations';
import { useWorkspace } from '../stores/workspace';
import { conflictAnswer, formatBytes, formatDate } from '../utils/operations';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const o = useOperations(), s = useWorkspace(), { t } = useI18n();
const policy = ref<Exclude<ConflictPolicy, 'ask'>>('skip'), all = ref(false), busy = ref(false);
watch(() => o.conflicts[0]?.request_id, () => { policy.value = 'skip'; all.value = false; });
async function answer(cancel = false) { const p = o.conflicts[0]; if (!p)
    return; busy.value = true; try {
    await app.answerPrompt(p.request_id, conflictAnswer(cancel ? 'skip' : policy.value, all.value));
    o.conflicts.shift();
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
</script>
<template>
  <Modal v-if="o.conflicts[0] && s.vault.unlocked" :title="t('sftp.conflict')" @close="answer(true)">
    <p class="mono break">{{ o.conflicts[0].info.path }}</p>
    <div class="comparison-grid">
      <div>
        <h3>{{ t('sftp.source') }}</h3>
        <strong>{{ formatBytes(o.conflicts[0].info.source_size) }}</strong>
        <p class="muted">{{ formatDate(o.conflicts[0].info.source_mtime == null ? null : o.conflicts[0].info.source_mtime * 1000) }}</p>
      </div>
      <div>
        <h3>{{ t('sftp.destination') }}</h3>
        <strong>{{ formatBytes(o.conflicts[0].info.dest_size) }}</strong>
        <p class="muted">{{ formatDate(o.conflicts[0].info.dest_mtime == null ? null : o.conflicts[0].info.dest_mtime * 1000) }}</p>
      </div>
    </div>
    <label class="field">
      <span>{{ t('sftp.resolve') }}</span>
      <span class="select-control"><select v-model="policy">
        <option v-for="value in ['overwrite','skip','rename','overwrite_if_newer','resume']" :key="value" :value="value">{{ t(`sftp.${value}`) }}</option>
      </select></span>
    </label>
    <label class="check mt">
      <input v-model="all" type="checkbox" />
      {{ t('sftp.applyAll') }}
    </label>
    <template #footer>
      <UiButton :label="t('sftp.skip')" :disabled="busy" @click="answer(true)" />
      <UiButton primary :label="t('app.continue')" :loading="busy" @click="answer()" />
    </template>
  </Modal>
</template>
