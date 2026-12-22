<script setup lang="ts">
import { ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useSudo } from '../stores/sudo';
import { useWorkspace } from '../stores/workspace';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const sudo = useSudo(), s = useWorkspace(), { t } = useI18n();
const password = ref(''), remember = ref(false);
watch(() => sudo.current, () => { password.value = ''; remember.value = false; });
async function submit() { const value = password.value; password.value = ''; await sudo.submit(value, remember.value); }
</script>
<template>
  <Modal v-if="sudo.current" :title="t('sudo.title')" :blocking="sudo.busy" @close="sudo.cancel">
    <form id="sudo-form" class="stack" @submit.prevent="submit">
      <p>{{ t('sudo.description', { host: s.hosts.find(h => h.id === sudo.current?.hostId)?.name || sudo.current.hostId }) }}</p>
      <label class="field"><span>{{ t('sudo.password') }}</span><input v-model="password" type="password" autocomplete="current-password" required autofocus :disabled="sudo.busy || sudo.error === 'sudo_denied'" /></label>
      <label class="check-label"><input v-model="remember" type="checkbox" :disabled="sudo.busy" />{{ t('sudo.remember') }}</label>
      <p v-if="sudo.error" role="alert" class="danger-text">{{ t(`errors.${sudo.error}`) }}</p>
    </form>
    <template #footer><UiButton :label="t('app.cancel')" :disabled="sudo.busy" @click="sudo.cancel" /><UiButton primary :label="t('sudo.continue')" type="submit" form="sudo-form" :loading="sudo.busy" :disabled="!password || sudo.error === 'sudo_denied'" /></template>
  </Modal>
</template>
