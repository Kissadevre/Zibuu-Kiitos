<script setup lang="ts">
import EmptyState from "../components/EmptyState.vue";
import { computed, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Gamepad2, Terminal, Pencil, Trash2, ShieldCheck, Plus } from 'lucide-vue-next';
import { minecraft } from '../api';
import type { MinecraftServerInput, MinecraftServerView } from '../bindings';
import { useMinecraft } from '../stores/minecraft';
import { useWorkspace } from '../stores/workspace';
import Modal from '../components/Modal.vue';
import UiButton from '../components/UiButton.vue';
import MinecraftConsole from '../components/MinecraftConsole.vue';
const { t } = useI18n(), state = useMinecraft(), workspace = useWorkspace();
const selected = computed(() => state.servers.find(s => s.id === state.selectedId));
const editing = ref(false), editId = ref<string | null>(null), deleting = ref<MinecraftServerView>(), busy = ref(false), loading = ref(false), error = ref(false);
const defaults = (): MinecraftServerInput => ({ name: '', host_id: null, mode: 'ssh', rcon_host: '127.0.0.1', rcon_port: 25575, password: null, server_dir: '', log_path: '', log_sudo: false });
const form = ref(defaults());
const hasPassword = computed(() => state.servers.find(s => s.id === editId.value)?.has_password);
const valid = computed(() => form.value.name.trim() && form.value.rcon_host.trim() && Number.isInteger(form.value.rcon_port) && form.value.rcon_port > 0 && form.value.rcon_port <= 65535 && (form.value.mode === 'direct' || form.value.host_id) && (!form.value.server_dir || form.value.server_dir.startsWith('/')) && (!form.value.log_path || form.value.log_path.startsWith('/')));
function edit(server?: MinecraftServerView) {
  editId.value = server?.id ?? null;
  form.value = server ? { name: server.name, host_id: server.host_id, mode: server.mode, rcon_host: server.rcon_host, rcon_port: server.rcon_port, password: null, server_dir: server.server_dir, log_path: server.log_path, log_sudo: server.log_sudo } : defaults();
  editing.value = true;
}
async function load() { loading.value = true; error.value = false; try { await state.load(); } catch (e) { error.value = true; workspace.error(e); } finally { loading.value = false; } }
async function save() {
  if (!valid.value || busy.value) return;
  busy.value = true;
  try { await minecraft.save(editId.value, { ...form.value, name: form.value.name.trim(), rcon_host: form.value.rcon_host.trim(), host_id: form.value.host_id || null, password: form.value.password || null }); await state.load(); editing.value = false; }
  catch (e) { workspace.error(e); } finally { busy.value = false; }
}
async function remove() {
  if (!deleting.value || busy.value) return;
  busy.value = true;
  try { await minecraft.remove(deleting.value.id); if (state.selectedId === deleting.value.id) state.selectedId = ''; await state.load(); deleting.value = undefined; }
  catch (e) { workspace.error(e); } finally { busy.value = false; }
}
onMounted(load);
</script>
<template>
  <div class="page-scroll minecraft-view">
    <header class="view-header"><div><h1> {{ t('minecraft.title') }}</h1><p>{{ t('minecraft.subtitle') }}</p></div><UiButton v-if="!selected && state.servers.length" primary @click="edit()"><Plus :size="16" />{{ t('minecraft.add') }}</UiButton><UiButton v-else-if="selected" :label="t('minecraft.back')" @click="state.selectedId = ''" /></header>
    <MinecraftConsole v-if="selected" :key="`${selected.id}-${selected.updated_at}`" :server="selected" @edit="edit(selected)" @close="state.selectedId = ''" />
    <template v-else>
      <p v-if="loading" role="status">{{ t('app.loading') }}</p><UiButton v-if="error" :label="t('app.retry')" @click="load" />
      <EmptyState v-if="!loading && !error && !state.servers.length" module="minecraft" :title="t('minecraft.empty')"><UiButton primary :label="t('minecraft.add')" @click="edit()" /></EmptyState>
      <div class="minecraft-servers">
        <article v-for="server in state.servers" :key="server.id" class="card minecraft-server" :data-testid="`mc-${server.id}`">
          <header><Gamepad2 :size="22" /><h2>{{ server.name }}</h2></header>
          <dl><div><dt>{{ t('minecraft.host') }}</dt><dd>{{ workspace.hosts.find(h => h.id === server.host_id)?.name || t('minecraft.noHost') }}</dd></div><div><dt>{{ t('minecraft.mode') }}</dt><dd><ShieldCheck v-if="server.mode === 'ssh'" :size="15" />{{ t(`minecraft.${server.mode}`) }}</dd></div><div><dt>{{ t('minecraft.address') }}</dt><dd class="mono">{{ server.rcon_host }}:{{ server.rcon_port }}</dd></div></dl>
          <footer><UiButton @click="state.selectedId = server.id"><Terminal :size="16" />{{ t('minecraft.open') }}</UiButton><UiButton iconOnly :aria-label="`${t('app.edit')} ${server.name}`" :title="t('app.edit')" @click="edit(server)"><Pencil :size="16" /></UiButton><UiButton iconOnly danger :aria-label="`${t('app.delete')} ${server.name}`" :title="t('app.delete')" @click="deleting = server"><Trash2 :size="16" /></UiButton></footer>
        </article>
      </div>
    </template>
    <Modal v-if="editing" :title="t(editId ? 'minecraft.edit' : 'minecraft.add')" :blocking="busy" @close="editing = false">
      <form id="mc-form" class="minecraft-form" @submit.prevent="save">
        <label class="field"><span>{{ t('minecraft.name') }}</span><input v-model="form.name" required autofocus /></label>
        <label class="field"><span>{{ t('minecraft.mode') }}</span><span class="select-control"><select v-model="form.mode"><option value="ssh">{{ t('minecraft.ssh') }}</option><option value="direct">{{ t('minecraft.direct') }}</option></select></span></label>
        <p class="callout">{{ t(form.mode === 'ssh' ? 'minecraft.sshHint' : 'minecraft.directHint') }}</p>
        <label class="field"><span>{{ t('minecraft.host') }}</span><span class="select-control"><select v-model="form.host_id" :required="form.mode === 'ssh'"><option :value="null">{{ t('minecraft.noHost') }}</option><option v-for="host in workspace.hosts" :key="host.id" :value="host.id">{{ host.name }}</option></select></span></label>
        <div class="minecraft-address"><label class="field"><span>{{ t('minecraft.address') }}</span><input v-model="form.rcon_host" required /></label><label class="field"><span>{{ t('minecraft.port') }}</span><input v-model.number="form.rcon_port" type="number" min="1" max="65535" required /></label></div>
        <label class="field"><span>{{ t('minecraft.password') }}</span><input v-model="form.password" :aria-label="t('minecraft.password')" type="password" autocomplete="new-password" :placeholder="hasPassword ? t('minecraft.stored') : ''" /><small v-if="hasPassword">{{ t('minecraft.stored') }} · {{ t('minecraft.keep') }}</small></label>
        <label class="field"><span>{{ t('minecraft.folder') }}</span><input v-model="form.server_dir" placeholder="/srv/minecraft" pattern="/.*" /></label>
        <label class="field"><span>{{ t('minecraft.logPath') }}</span><input v-model="form.log_path" :aria-label="t('minecraft.logPath')" :placeholder="`${form.server_dir || '<carpeta>'}/logs/latest.log`" pattern="/.*" /><small>{{ t('minecraft.logDefault') }}</small></label>
        <label class="check-label"><input v-model="form.log_sudo" type="checkbox" />{{ t('minecraft.logSudo') }}</label>
      </form>
      <template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="editing = false" /><UiButton primary type="submit" form="mc-form" :label="t(editId ? 'app.save' : 'app.create')" :disabled="!valid || busy" :loading="busy" /></template>
    </Modal>
    <Modal v-if="deleting" :title="t('app.deleteNamed', { name: deleting.name })" :blocking="busy" @close="deleting = undefined"><p>{{ t('minecraft.deleteWarning') }}</p><template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="deleting = undefined" /><UiButton danger :label="t('app.delete')" :loading="busy" @click="remove" /></template></Modal>
  </div>
</template>
