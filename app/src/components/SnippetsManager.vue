<script setup lang="ts">
import { nextTick, ref, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { snippets } from '../api';
import type { Snippet, SnippetInput } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
import VariablesEditor from './VariablesEditor.vue';
const formElement = ref<HTMLElement>();
const emit = defineEmits<{
    close: [
    ];
}>(), s = useWorkspace(), { t } = useI18n(), items = ref<Snippet[]>([]), editing = ref(false), id = ref<string | null>(null), tags = ref(''), deleting = ref<Snippet>(), busy = ref(false);
const draft = ref<SnippetInput>({ name: '', script: '', shell: 'bash', variables: [], tags: [] });
async function load() { items.value = await snippets.list(); }
function edit(item?: Snippet) { id.value = item?.id ?? null; draft.value = item ? JSON.parse(JSON.stringify(item)) : { name: '', script: '', shell: 'bash', variables: [], tags: [] }; tags.value = item?.tags.join(', ') || ''; editing.value = true; void nextTick(() => formElement.value?.querySelector<HTMLInputElement>('input')?.focus()); }
async function save() { busy.value = true; try {
    await snippets.save(id.value, { ...draft.value, tags: tags.value.split(',').map(v => v.trim()).filter(Boolean) });
    editing.value = false;
    await load();
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
async function remove() { await s.run(async () => { await snippets.remove(deleting.value!.id); deleting.value = undefined; await load(); }); }
onMounted(() => s.run(load));
</script>
<template>
  <Modal :title="t('snippets.title')" wide @close="emit('close')">
    <template v-if="!editing">
      <p class="muted">{{ t('snippets.hint') }}</p>
      <div v-for="item in items" :key="item.id" class="snippet-row">
        <div class="section-heading">
          <strong>{{ item.name }}</strong>
          <div class="actions">
            <UiButton :label="t('app.edit')" @click="edit(item)" />
            <UiButton danger :label="t('app.delete')" @click="deleting=item" />
          </div>
        </div>
        <pre class="mono">{{ item.script }}</pre>
        <small class="muted">{{ item.tags.join(' · ') }}</small>
      </div>
      <UiButton :label="t('snippets.new')" @click="edit()" />
    </template>
    <form v-else ref="formElement" id="snippet-form" class="stack" @submit.prevent="save">
      <label class="field">
        <span>{{ t('app.name') }}</span>
        <input v-model="draft.name" required autofocus />
      </label>
      <label class="field">
        <span>{{ t('automations.script') }}</span>
        <textarea v-model="draft.script" class="mono" required rows="5" />
      </label>
      <div class="form-grid">
        <label class="field">
          <span>{{ t('automations.shell') }}</span>
          <span class="select-control"><select v-model="draft.shell">
            <option value="bash">{{ t("snippets.bash") }}</option>
            <option value="sh">{{ t("snippets.sh") }}</option>
          </select></span>
        </label>
        <label class="field">
          <span>{{ t('hosts.tags') }}</span>
          <input v-model="tags" />
        </label>
      </div>
      <VariablesEditor v-model="draft.variables" />
    </form>
    <div v-if="deleting" class="callout danger">
      <p>{{ t('app.deleteNamed',{name:deleting.name}) }}</p>
      <div class="actions">
        <UiButton :label="t('app.cancel')" @click="deleting=undefined" />
        <UiButton danger :label="t('app.delete')" @click="remove" />
      </div>
    </div>
    <template #footer>
      <UiButton :label="t(editing?'app.cancel':'app.close')" @click="editing?(editing=false):emit('close')" />
      <UiButton v-if="editing" primary :label="t(id ? 'app.save' : 'app.create')" type="submit" form="snippet-form" :loading="busy" />
    </template>
  </Modal>
</template>
