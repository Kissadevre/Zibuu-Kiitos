<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { vnc } from '../api';
import type { VncDesktopInput, VncDesktopView } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { useVnc } from '../stores/vnc';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const props = defineProps<{ desktop?: VncDesktopView }>(), emit = defineEmits<{ close: []; saved: [] }>();
const { t } = useI18n(), workspace = useWorkspace(), state = useVnc(), busy = ref(false), clearPassword = ref(false);
const form = ref<VncDesktopInput>({ name: props.desktop?.name || '', host_id: props.desktop?.host_id || null, mode: props.desktop?.mode || 'ssh', vnc_host: props.desktop?.vnc_host || '127.0.0.1', vnc_port: props.desktop?.vnc_port || 5900, password: null, quality: props.desktop?.quality ?? 6, compression: props.desktop?.compression ?? 2 });
const valid = computed(() => form.value.name.trim() && form.value.vnc_host.trim() && Number.isInteger(form.value.vnc_port) && form.value.vnc_port > 0 && form.value.vnc_port <= 65535 && (form.value.mode === 'direct' || form.value.host_id) && new TextEncoder().encode(form.value.password || '').length <= 8);
async function save() {
  if (!valid.value || busy.value) return; busy.value = true;
  try { await vnc.save(props.desktop?.id || null, { ...form.value, name: form.value.name.trim(), vnc_host: form.value.vnc_host.trim(), password: clearPassword.value ? '' : form.value.password || null }); await state.load(); emit('saved'); }
  catch (e) { workspace.error(e); } finally { busy.value = false; }
}
</script>
<template>
  <Modal :baseZIndex="1400" :title="t(desktop ? 'vnc.edit' : 'vnc.add')" :blocking="busy" @close="emit('close')">
    <form id="vnc-desktop-form" class="vnc-form" @submit.prevent="save">
      <label class="field"><span>{{ t('vnc.name') }}</span><input v-model="form.name" required autofocus /></label>
      <label class="field"><span>{{ t('vnc.mode') }}</span><span class="select-control"><select v-model="form.mode" :aria-label="t('vnc.mode')"><option value="ssh">{{ t('vnc.ssh') }}</option><option value="direct">{{ t('vnc.direct') }}</option></select></span></label>
      <p class="callout" :class="{ 'warning-text': form.mode === 'direct' }">{{ t(form.mode === 'ssh' ? 'vnc.sshHint' : 'vnc.directHint') }}</p>
      <label class="field"><span>{{ t('vnc.host') }}</span><span class="select-control"><select v-model="form.host_id" :aria-label="t('vnc.host')" :required="form.mode === 'ssh'"><option :value="null">{{ t('vnc.noHost') }}</option><option v-for="host in workspace.hosts" :key="host.id" :value="host.id">{{ host.name }}</option></select></span></label>
      <div class="vnc-form-pair"><label class="field"><span>{{ t('vnc.address') }}</span><input v-model="form.vnc_host" required /></label><label class="field"><span>{{ t('vnc.port') }}</span><input v-model.number="form.vnc_port" type="number" min="1" max="65535" required /></label></div>
      <small>{{ t('vnc.portHint') }}</small>
      <label class="field"><span>{{ t('vnc.password') }}</span><input v-model="form.password" :aria-label="t('vnc.password')" type="password" autocomplete="new-password" maxlength="8" :disabled="clearPassword" :placeholder="desktop?.has_password ? t('vnc.stored') : ''" /><small v-if="desktop?.has_password">{{ t('vnc.stored') }}</small><small v-if="desktop?.has_password">{{ t('vnc.keep') }}</small><small>{{ t('vnc.passwordLimit') }}</small></label>
      <label v-if="desktop?.has_password" class="check-label"><input v-model="clearPassword" type="checkbox" />{{ t('vnc.clearPassword') }}</label>
      <fieldset class="vnc-settings"><legend>{{ t('vnc.largeSettings') }}</legend><label class="field"><span>{{ t('vnc.quality') }} <output>{{ form.quality }}</output></span><input v-model.number="form.quality" :aria-label="t('vnc.quality')" type="range" min="0" max="9" /><small>{{ t('vnc.qualityHint') }}</small></label><label class="field"><span>{{ t('vnc.compression') }} <output>{{ form.compression }}</output></span><input v-model.number="form.compression" :aria-label="t('vnc.compression')" type="range" min="0" max="9" /><small>{{ t('vnc.compressionHint') }}</small></label></fieldset>
    </form>
    <template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="emit('close')" /><UiButton primary type="submit" form="vnc-desktop-form" :label="t(desktop ? 'app.save' : 'app.create')" :disabled="!valid || busy" :loading="busy" /></template>
  </Modal>
</template>
