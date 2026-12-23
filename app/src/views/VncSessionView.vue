<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { LayoutGrid, Pencil } from 'lucide-vue-next';
import { useVnc } from '../stores/vnc';
import { useWorkspace } from '../stores/workspace';
import type { VncDesktopView } from '../bindings';
import { mosaicColumns } from '../utils/vnc';
import VncScreen from '../components/VncScreen.vue';
import VncDesktopForm from '../components/VncDesktopForm.vue';
import VncMosaicForm from '../components/VncMosaicForm.vue';
import UiButton from '../components/UiButton.vue';
const props = defineProps<{ id: string; mosaic?: boolean }>();
const { t } = useI18n(), state = useVnc(), workspace = useWorkspace(), root = ref<HTMLElement>(), width = ref(900), controlledId = ref(''), editing = ref<VncDesktopView>(), editMosaic = ref(false), loading = ref(false), failed = ref(false);
const desktop = computed(() => state.desktops.find(d => d.id === props.id)), mosaicData = computed(() => state.mosaics.find(m => m.id === props.id));
const ordered = computed(() => (mosaicData.value?.desktops || []).map(id => state.desktops.find(d => d.id === id)).filter((d): d is VncDesktopView => !!d));
const columns = computed(() => mosaicColumns(ordered.value.length, mosaicData.value?.columns || 0, width.value));
let observer: ResizeObserver, resizeFrame = 0;
async function load() { loading.value = true; failed.value = false; try { await state.load(); } catch (e) { failed.value = true; workspace.error(e); } finally { loading.value = false; } }
function saved() { editing.value = undefined; editMosaic.value = false; const item = props.mosaic ? mosaicData.value : desktop.value; const tab = workspace.tabs.find(t => t.vncId === props.id && t.kind === (props.mosaic ? 'vnc-mosaic' : 'vnc-desktop')); if (item && tab) tab.title = item.name; }
onMounted(() => { observer = new ResizeObserver(entries => { const nextWidth = Math.round(entries[0]?.contentRect.width || 900); cancelAnimationFrame(resizeFrame); resizeFrame = requestAnimationFrame(() => { if (width.value !== nextWidth) width.value = nextWidth; }); }); if (root.value) observer.observe(root.value); void load(); });
onBeforeUnmount(() => { observer?.disconnect(); cancelAnimationFrame(resizeFrame); });
</script>
<template>
  <div ref="root" class="vnc-session-view" :class="{ 'vnc-mosaic-view': mosaic }">
    <p v-if="loading && !state.desktops.length" role="status">{{ t('app.loading') }}</p><UiButton v-if="failed" :label="t('app.retry')" @click="load" />
    <template v-if="mosaic && mosaicData"><header class="vnc-mosaic-header"><div><h1><LayoutGrid :size="23" />{{ mosaicData.name }}<span class="count">{{ ordered.length }}</span></h1><p>{{ t(controlledId ? 'vnc.focusHint' : 'vnc.tileHint') }}</p></div><UiButton :aria-label="t('vnc.editMosaic')" @click="editMosaic = true"><Pencil :size="16" />{{ t('app.edit') }}</UiButton></header><div class="vnc-live-grid" :style="{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }"><VncScreen v-for="(d, i) in ordered" :key="`${d.id}-${mosaicData.updated_at}`" :desktop="d" tile :control="controlledId === d.id" :quality="mosaicData.quality" :compression="mosaicData.compression" :delay="i * 150" @open="workspace.openVnc(d.id, d.name)" @control="controlledId = controlledId === d.id ? '' : d.id" @edit="editing = d" /></div></template>
    <template v-else-if="desktop"><div class="vnc-single-edit"><UiButton :aria-label="t('vnc.editConnection')" @click="editing = desktop"><Pencil :size="15" />{{ t('vnc.editConnection') }}</UiButton></div><VncScreen :desktop="desktop" @edit="editing = desktop" /></template>
    <VncDesktopForm v-if="editing" :desktop="editing" @close="editing = undefined" @saved="saved" /><VncMosaicForm v-if="editMosaic && mosaicData" :mosaic="mosaicData" @close="editMosaic = false" @saved="saved" />
  </div>
</template>
