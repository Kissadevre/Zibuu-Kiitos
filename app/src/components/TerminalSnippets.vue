<script setup lang="ts">
import { ref, watch, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { Code } from 'lucide-vue-next';
import { snippets } from '../api';
import type { Snippet } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const props = defineProps<{
    targetName: string;
    disabled: boolean;
    broadcast: boolean;
}>(), emit = defineEmits<{
    insert: [
        string
    ];
}>(), s = useWorkspace(), { t } = useI18n(), open = ref(false), items = ref<Snippet[]>([]), selected = ref<Snippet>(), values = ref<Record<string, string>>({}), rendered = ref<string | null>(null), busy = ref(false);
let generation = 0;
function invalidate() { ++generation; rendered.value = null; busy.value = false; }
watch([selected, values, open, () => s.vault.unlocked], invalidate, { deep: true, flush: 'sync' });
onBeforeUnmount(invalidate);
async function show() { invalidate(); open.value = true; selected.value = undefined; await s.run(async () => { items.value = await snippets.list(); }); }
async function choose(item: Snippet) { selected.value = item; values.value = Object.fromEntries(item.variables.map(v => [v.name, v.default])); await render(); }
async function render() { if (!selected.value)
    return; const ticket = ++generation; busy.value = true; rendered.value = null; try {
    const result = await snippets.render(selected.value.script, { ...values.value });
    if (ticket === generation) rendered.value = result;
}
catch (e) {
    if (ticket === generation) s.error(e);
}
finally {
    if (ticket === generation) busy.value = false;
} }
function insert() { if (rendered.value === null || busy.value)
    return; emit('insert', rendered.value); open.value = false; }
</script>
<template>
  <UiButton :label="t('snippets.title')" :disabled="disabled" @click="show">
    <Code :size="16" />
    {{ t('snippets.title') }}
  </UiButton>
  <Modal v-if="open && s.vault.unlocked" :title="t('snippets.insertTitle')" wide @close="open=false">
    <p class="callout" :class="{warning:broadcast}">{{ t(broadcast?'snippets.broadcastTarget':'snippets.target',{name:props.targetName}) }}</p>
    <div class="snippet-picker">
      <button v-for="item in items" :key="item.id" class="sidebar-item" :class="{selected:selected?.id===item.id}" @click="choose(item)">
        <Code :size="16" />
        {{ item.name }}
      </button>
      <p v-if="!items.length">{{ t('app.empty') }}</p>
    </div>
    <form v-if="selected" class="stack mt" @submit.prevent="render">
      <label v-for="variable in selected.variables" :key="variable.name" class="field">
        <span>{{ variable.name }}</span>
        <input v-model="values[variable.name]" />
      </label>
      <UiButton v-if="selected.variables.length" type="submit" :label="t('snippets.render')" :loading="busy" />
      <pre v-if="rendered!==null" class="paste-preview">{{ rendered }}</pre>
    </form>
    <template #footer>
      <UiButton :label="t('app.cancel')" @click="open=false" />
      <UiButton primary :label="t('snippets.insert')" :disabled="rendered===null || busy" @click="insert" />
    </template>
  </Modal>
</template>
