<script setup lang="ts">
import { ref } from 'vue';
import { storeToRefs } from 'pinia';
import { useI18n } from 'vue-i18n';
import { Square, X } from 'lucide-vue-next';
import { useDocker } from '../stores/docker';
import UiButton from './UiButton.vue';
import Modal from './Modal.vue';
const { t } = useI18n(), state = useDocker(), { update } = storeToRefs(state);
const confirmStop = ref(false);
async function stop() { await state.stopUpdate(); if (update.value?.status !== 'updating') confirmStop.value = false; }
</script>
<template>
  <section v-if="update" class="docker-output" :aria-label="t('docker.output', { name: update.project })">
    <header class="docker-panel-header">
<h3>{{ t('docker.output', { name: update.project }) }}</h3><span class="grow" />
      <UiButton v-if="update.status === 'updating'" :label="t('docker.stopUpdate')" :disabled="!update.streamId || update.stopping" @click="confirmStop = true"><Square :size="14" />{{ t('docker.stopUpdate') }}</UiButton>
      <button v-else class="plain" :aria-label="t('docker.closeOutput')" @click="state.clearUpdate()"><X :size="18" /></button>
    </header>
    <p class="docker-poll-note">{{ t('docker.updateHost', { name: update.hostName || update.hostId }) }}</p>
    <p role="status" class="docker-stream-status">{{ t(`docker.${update.status}`) }}<span v-if="update.code !== null"> · {{ t('docker.exitCode', { code: update.code }) }}</span></p>
    <p v-if="update.error" role="alert" class="callout warning">{{ t(`errors.${update.error}`) }}</p><p v-if="update.detail">{{ update.detail }}</p>
    <pre class="docker-stream-output" tabindex="0" :aria-label="t('docker.output', { name: update.project })">{{ update.output || t('app.loading') }}</pre>
    <Modal v-if="confirmStop" :blocking="update.stopping" :title="t('docker.stopUpdateConfirm', { name: update.project })" @close="confirmStop = false">
      <p>{{ t('docker.stopUpdateHelp') }}</p><template #footer><UiButton :label="t('app.cancel')" :disabled="update.stopping" @click="confirmStop = false" /><UiButton primary :label="t('docker.stopUpdate')" :loading="update.stopping" @click="stop" /></template>
    </Modal>
  </section>
</template>
