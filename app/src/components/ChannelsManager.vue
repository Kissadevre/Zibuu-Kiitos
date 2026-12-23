<script setup lang="ts">
import { nextTick, ref, reactive, onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { channels } from '../api';
import type { NotificationChannel, ChannelInput, ChannelConfig } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const formElement = ref<HTMLElement>();
const emit = defineEmits<{
    close: [
    ];
}>(), s = useWorkspace(), { t } = useI18n(), items = ref<NotificationChannel[]>([]), editing = ref(false), id = ref<string | null>(null), hasSecret = ref(false), busy = ref(false), deleting = ref<NotificationChannel>();
const draft = reactive<ChannelInput>({ name: '', kind: 'native', config: {}, secret: null, enabled: true }), config = reactive<ChannelConfig>({ chat_id: '', template: null });
async function load() { items.value = await channels.list(); }
function edit(item?: NotificationChannel) { id.value = item?.id ?? null; hasSecret.value = !!item?.has_secret; Object.assign(draft, { name: item?.name || '', kind: item?.kind || 'native', secret: null, enabled: item?.enabled ?? true }); Object.assign(config, { chat_id: '', template: null }, item?.config || {}); editing.value = true; void nextTick(() => formElement.value?.querySelector<HTMLInputElement>('input')?.focus()); }
async function save() { busy.value = true; try {
    await channels.save(id.value, { ...draft, secret: draft.secret || null, config: { ...config } });
    draft.secret = null;
    editing.value = false;
    await load();
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
async function remove() { if (!deleting.value)
    return; await s.run(async () => { await channels.remove(deleting.value!.id); deleting.value = undefined; await load(); }); }
onMounted(() => s.run(load));
onBeforeUnmount(() => { draft.secret = null; });
</script>
<template>
  <Modal :title="t('monitoring.channels')" wide @close="emit('close')">
    <div v-if="!editing" class="stack">
      <div v-for="item in items" :key="item.id" class="entity-row">
        <div>
          <strong>{{ item.name }}</strong>
          <small class="muted"> · {{ t(`channels.${item.kind}`) }}</small>
        </div>
        <div class="actions">
          <UiButton :label="t('monitoring.test')" @click="s.run(async()=>{await channels.test(item.id);s.notify(t('channels.testSent'))})" />
          <UiButton :label="t('app.edit')" @click="edit(item)" />
          <UiButton danger :label="t('app.delete')" @click="deleting=item" />
        </div>
      </div>
      <UiButton :label="t('channels.new')" @click="edit()" />
    </div>
    <form v-else ref="formElement" id="channel-form" class="stack" @submit.prevent="save">
      <label class="field">
        <span>{{ t('app.name') }}</span>
        <input v-model="draft.name" required />
      </label>
      <label class="field">
        <span>{{ t('monitoring.kind') }}</span>
        <span class="select-control"><select :aria-label="t('monitoring.kind')" v-model="draft.kind" @change="draft.secret=null">
          <option v-for="kind in ['native','webhook','telegram']" :key="kind" :value="kind">{{ t(`channels.${kind}`) }}</option>
        </select></span>
      </label>
      <p v-if="hasSecret" class="callout">{{ t('monitoring.savedSecret') }}</p>
      <label v-if="draft.kind!=='native'" class="field">
        <span>{{ t(draft.kind==='webhook'?'channels.url':'channels.token') }}</span>
        <input v-model="draft.secret" type="password" :required="!hasSecret" autocomplete="new-password" :placeholder="hasSecret?t('monitoring.savedPlaceholder'):undefined" />
      </label>
      <label v-if="draft.kind==='telegram'" class="field">
        <span>{{ t('channels.chatId') }}</span>
        <input v-model="config.chat_id" required />
      </label>
      <label v-if="draft.kind==='webhook'" class="field">
        <span>{{ t('channels.template') }}</span>
        <textarea v-model="config.template" rows="3" />
      </label>
      <label class="check">
        <input v-model="draft.enabled" type="checkbox" />
        {{ t('monitoring.enabled') }}
      </label>
    </form>
    <div v-if="deleting" class="callout danger">
      <p>{{ t('app.deleteNamed',{name:deleting.name}) }}</p>
      <div class="actions">
        <UiButton :label="t('app.cancel')" @click="deleting=undefined" />
        <UiButton danger :label="t('app.delete')" @click="remove" />
      </div>
    </div>
    <template #footer>
      <UiButton :label="t(editing?'app.cancel':'app.close')" @click="editing?(editing=false,draft.secret=null):emit('close')" />
      <UiButton v-if="editing" primary :label="t(id ? 'app.save' : 'app.create')" form="channel-form" type="submit" :loading="busy" />
    </template>
  </Modal>
</template>
