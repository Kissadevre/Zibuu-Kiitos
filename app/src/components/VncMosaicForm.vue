<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { ArrowUp, ArrowDown, X } from 'lucide-vue-next';
import { vnc } from '../api';
import type { VncMosaic, VncMosaicInput } from '../bindings';
import { useVnc } from '../stores/vnc';
import { useWorkspace } from '../stores/workspace';
import { moveDesktop } from '../utils/vnc';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const props = defineProps<{ mosaic?: VncMosaic }>(), emit = defineEmits<{ close: []; saved: [] }>();
const { t } = useI18n(), state = useVnc(), workspace = useWorkspace(), busy = ref(false), choice = ref('');
const form = ref<VncMosaicInput>({ name: props.mosaic?.name || '', desktops: [...(props.mosaic?.desktops || [])], columns: props.mosaic?.columns || 0, quality: props.mosaic?.quality ?? 2, compression: props.mosaic?.compression ?? 9 });
const available = computed(() => state.desktops.filter(d => !form.value.desktops.includes(d.id))), valid = computed(() => form.value.name.trim() && form.value.desktops.length > 0 && form.value.desktops.length <= 16);
function add() { if (choice.value && form.value.desktops.length < 16) form.value.desktops.push(choice.value); choice.value = ''; }
async function save() {
  if (!valid.value || busy.value) return; busy.value = true;
  try { await vnc.saveMosaic(props.mosaic?.id || null, { ...form.value, name: form.value.name.trim() }); await state.load(); emit('saved'); }
  catch (e) { workspace.error(e); } finally { busy.value = false; }
}
</script>
<template>
  <Modal :baseZIndex="1400" :title="t(mosaic ? 'vnc.editMosaic' : 'vnc.addMosaic')" :blocking="busy" @close="emit('close')">
    <form id="vnc-mosaic-form" class="vnc-form" @submit.prevent="save">
      <label class="field"><span>{{ t('vnc.name') }}</span><input v-model="form.name" required autofocus /></label>
      <label class="field"><span>{{ t('vnc.choose') }}</span><span class="select-control"><select v-model="choice" :aria-label="t('vnc.choose')" :disabled="form.desktops.length >= 16" @change="add"><option value="">{{ t('vnc.choose') }}</option><option v-for="d in available" :key="d.id" :value="d.id">{{ d.name }}</option></select></span><small>{{ t('vnc.chooseHint') }}</small></label>
      <div><h3>{{ t('vnc.selected', { count: form.desktops.length }) }}</h3><ol class="vnc-order"><li v-for="(id, i) in form.desktops" :key="id"><span>{{ state.desktops.find(d => d.id === id)?.name }}</span><UiButton type="button" iconOnly :aria-label="t('vnc.up', { name: state.desktops.find(d => d.id === id)?.name })" :disabled="i === 0" @click="form.desktops = moveDesktop(form.desktops, i, -1)"><ArrowUp :size="15" /></UiButton><UiButton type="button" iconOnly :aria-label="t('vnc.down', { name: state.desktops.find(d => d.id === id)?.name })" :disabled="i === form.desktops.length - 1" @click="form.desktops = moveDesktop(form.desktops, i, 1)"><ArrowDown :size="15" /></UiButton><UiButton type="button" iconOnly :aria-label="t('vnc.remove', { name: state.desktops.find(d => d.id === id)?.name })" @click="form.desktops.splice(i, 1)"><X :size="15" /></UiButton></li></ol></div>
      <label class="field"><span>{{ t('vnc.columns') }}</span><span class="select-control"><select v-model.number="form.columns" :aria-label="t('vnc.columns')"><option :value="0">{{ t('vnc.auto') }}</option><option v-for="n in 8" :key="n" :value="n">{{ n }}</option></select></span></label>
      <fieldset class="vnc-settings"><legend>{{ t('vnc.tileSettings') }}</legend><label class="field"><span>{{ t('vnc.quality') }} <output>{{ form.quality }}</output></span><input v-model.number="form.quality" :aria-label="t('vnc.quality')" type="range" min="0" max="9" /><small>{{ t('vnc.qualityHint') }}</small></label><label class="field"><span>{{ t('vnc.compression') }} <output>{{ form.compression }}</output></span><input v-model.number="form.compression" :aria-label="t('vnc.compression')" type="range" min="0" max="9" /><small>{{ t('vnc.compressionHint') }}</small></label></fieldset>
    </form>
    <template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="emit('close')" /><UiButton primary type="submit" form="vnc-mosaic-form" :label="t(mosaic ? 'app.save' : 'app.create')" :disabled="!valid || busy" :loading="busy" /></template>
  </Modal>
</template>
