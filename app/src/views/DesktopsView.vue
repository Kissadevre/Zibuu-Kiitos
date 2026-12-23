<script setup lang="ts">
import EmptyState from "../components/EmptyState.vue";
import { useNavigation } from "../stores/navigation";
const navigation = useNavigation();
import { onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Monitor, LayoutGrid, Plus, Pencil, Trash2, ShieldCheck, ShieldAlert } from 'lucide-vue-next';
import { vnc } from '../api';
import type { VncDesktopView, VncMosaic } from '../bindings';
import { useVnc } from '../stores/vnc';
import { useWorkspace } from '../stores/workspace';
import UiButton from '../components/UiButton.vue';
import Modal from '../components/Modal.vue';
import VncDesktopForm from '../components/VncDesktopForm.vue';
import VncMosaicForm from '../components/VncMosaicForm.vue';
const { t } = useI18n(), state = useVnc(), workspace = useWorkspace();
const editing = ref(false), editDesktop = ref<VncDesktopView>(), editMosaic = ref<VncMosaic>(), removing = ref<{ id: string; name: string; mosaic: boolean }>(), busy = ref(false), loading = ref(false), failed = ref(false);
function edit(item?: VncDesktopView | VncMosaic) { editDesktop.value = state.section === 'desktops' ? item as VncDesktopView : undefined; editMosaic.value = state.section === 'mosaics' ? item as VncMosaic : undefined; editing.value = true; }
async function load() { loading.value = true; failed.value = false; try { await state.load(); } catch (e) { failed.value = true; workspace.error(e); } finally { loading.value = false; } }
async function remove() {
  if (!removing.value || busy.value) return; busy.value = true;
  try { const { id, mosaic } = removing.value; if (mosaic) await vnc.removeMosaic(id); else await vnc.remove(id); workspace.tabs = workspace.tabs.filter(tab => !(tab.vncId === id && tab.kind === (mosaic ? 'vnc-mosaic' : 'vnc-desktop'))); await state.load(); removing.value = undefined; }
  catch (e) { workspace.error(e); } finally { busy.value = false; }
}
onMounted(load);
</script>
<template>
  <div class="page-scroll vnc-manager">
    <header class="view-header"><div><h1>{{ t(state.section === 'desktops' ? 'vnc.title' : 'vnc.mosaics') }}</h1><p>{{ t('vnc.subtitle') }}</p></div><UiButton v-if="state.section === 'desktops' ? state.desktops.length : state.mosaics.length" primary @click="edit()"><Plus :size="16" />{{ t(state.section === 'desktops' ? 'vnc.add' : 'vnc.addMosaic') }}</UiButton></header>
    <nav v-if="navigation.collapsed" class="vnc-sections" :aria-label="t('vnc.title')"><button :class="{ selected: state.section === 'desktops' }" @click="state.section = 'desktops'"><Monitor :size="16" />{{ t('vnc.desktops') }}<span>{{ state.desktops.length }}</span></button><button :class="{ selected: state.section === 'mosaics' }" @click="state.section = 'mosaics'"><LayoutGrid :size="16" />{{ t('vnc.mosaics') }}<span>{{ state.mosaics.length }}</span></button></nav>
    <p v-if="loading" role="status">{{ t('app.loading') }}</p><UiButton v-if="failed" :label="t('app.retry')" @click="load" />
    <template v-else-if="!loading">
      <EmptyState v-if="state.section === 'desktops' ? !state.desktops.length : !state.mosaics.length" :module="state.section === 'desktops' ? 'desktops' : 'vnc-mosaic'" :title="t(state.section === 'desktops' ? 'vnc.empty' : 'vnc.emptyMosaics')"><UiButton primary :label="t(state.section === 'desktops' ? 'vnc.add' : 'vnc.addMosaic')" @click="edit()" /></EmptyState>
      <div v-else-if="state.section === 'desktops'" class="vnc-cards"><article v-for="d in state.desktops" :key="d.id" class="card vnc-card" :data-testid="`desktop-${d.id}`"><div class="vnc-card-icon"><Monitor :size="24" /></div><h2>{{ d.name }}</h2><p class="vnc-connection"><ShieldCheck v-if="d.mode === 'ssh'" :size="15" /><ShieldAlert v-else :size="15" />{{ t(`vnc.${d.mode}`) }}</p><p class="mono vnc-address">{{ d.vnc_host }}:{{ d.vnc_port }}</p><small v-if="d.mode === 'ssh'">{{ workspace.hosts.find(h => h.id === d.host_id)?.name }}</small><footer><UiButton @click="workspace.openVnc(d.id, d.name)">{{ t('vnc.open') }}</UiButton><UiButton iconOnly :aria-label="`${t('app.edit')} ${d.name}`" @click="edit(d)"><Pencil :size="15" /></UiButton><UiButton iconOnly danger :aria-label="`${t('app.delete')} ${d.name}`" @click="removing = { id: d.id, name: d.name, mosaic: false }"><Trash2 :size="15" /></UiButton></footer></article></div>
      <div v-else class="vnc-cards"><article v-for="m in state.mosaics" :key="m.id" class="card vnc-card" :data-testid="`mosaic-${m.id}`"><div class="vnc-mosaic-preview"><span v-for="n in Math.min(9, m.desktops.length)" :key="n"><Monitor :size="18" /></span></div><h2>{{ m.name }}</h2><p>{{ t('vnc.count', { count: m.desktops.length }) }} · {{ m.columns ? `${t('vnc.columns')}: ${m.columns}` : t('vnc.auto') }}</p><footer><UiButton @click="workspace.openVnc(m.id, m.name, true)">{{ t('vnc.openMosaic') }}</UiButton><UiButton iconOnly :aria-label="`${t('app.edit')} ${m.name}`" @click="edit(m)"><Pencil :size="15" /></UiButton><UiButton iconOnly danger :aria-label="`${t('app.delete')} ${m.name}`" @click="removing = { id: m.id, name: m.name, mosaic: true }"><Trash2 :size="15" /></UiButton></footer></article></div>
    </template>
    <p class="vnc-license">{{ t('vnc.license') }}</p>
    <VncDesktopForm v-if="editing && state.section === 'desktops'" :desktop="editDesktop" @close="editing = false" @saved="editing = false" /><VncMosaicForm v-if="editing && state.section === 'mosaics'" :mosaic="editMosaic" @close="editing = false" @saved="editing = false" />
    <Modal v-if="removing" :title="t('app.deleteNamed', { name: removing.name })" :blocking="busy" @close="removing = undefined"><p>{{ t(removing.mosaic ? 'vnc.deleteMosaicWarning' : 'vnc.deleteWarning') }}</p><template #footer><UiButton :label="t('app.cancel')" :disabled="busy" @click="removing = undefined" /><UiButton danger :label="t('app.delete')" :loading="busy" @click="remove" /></template></Modal>
  </div>
</template>
