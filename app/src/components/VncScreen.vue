<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Camera, ClipboardPaste, Keyboard, RefreshCw, Maximize2, MousePointer2, Circle, TriangleAlert } from 'lucide-vue-next';
import RFB from '@novnc/novnc';
import { RfbTransport } from '../vnc/transport';
import { vnc, type VncChannel } from '../api';
import type { VncDesktopView } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { specialKeys, vncError } from '../utils/vnc';
import UiButton from './UiButton.vue';
import Modal from './Modal.vue';
const props = defineProps<{ desktop: VncDesktopView; tile?: boolean; control?: boolean; quality?: number; compression?: number; delay?: number }>();
const emit = defineEmits<{ open: []; edit: []; control: [] }>();
const { t } = useI18n(), workspace = useWorkspace(), target = ref<HTMLElement>(), status = ref<'connecting' | 'connected' | 'disconnected'>('connecting'), failure = ref<ReturnType<typeof vncError>>(), credentialsBug = ref(false);
const clipboardOpen = ref(false), clipboardText = ref(''), special = ref('cad');
const controlled = computed(() => !props.tile || props.control);
let rfb: RFB | undefined, channel: VncChannel | undefined, generation = 0, disposed = false, timer: ReturnType<typeof setTimeout> | undefined;
const message = computed(() => credentialsBug.value ? t('vnc.errors.credentials') : failure.value ? t(failure.value.key, { detail: failure.value.detail }) : '');
function stop() { generation++; clearTimeout(timer); rfb?.disconnect(); rfb = undefined; channel?.close(); channel = undefined; }
async function connect() {
  stop(); if (disposed || document.hidden) return;
  status.value = 'connecting'; failure.value = undefined; credentialsBug.value = false;
  const ticket = generation;
  try {
    const transport = await vnc.connect(props.desktop.id);
    if (disposed || ticket !== generation || document.hidden) { transport.close(); return; }
    channel = transport;
    const client = new RFB(target.value!, new RfbTransport(transport), { shared: true }); rfb = client;
    client.viewOnly = !controlled.value; client.scaleViewport = true; client.focusOnClick = true;
    client.qualityLevel = props.quality ?? props.desktop.quality; client.compressionLevel = props.compression ?? props.desktop.compression;
    client.background = getComputedStyle(document.documentElement).getPropertyValue('--terminal-bg').trim();
    client.addEventListener('connect', () => { if (ticket === generation) status.value = 'connected'; });
    client.addEventListener('disconnect', () => {
      if (ticket !== generation) return;
      status.value = 'disconnected'; failure.value = vncError({ code: transport.closeCode || 'vnc_closed', detail: transport.closeMessage || '' });
      rfb = undefined; channel = undefined;
    });
    client.addEventListener('credentialsrequired', () => { if (ticket !== generation) return; stop(); status.value = 'disconnected'; credentialsBug.value = true; });
    client.addEventListener('clipboard', event => { if (!controlled.value) return; void remoteClipboard((event as globalThis.CustomEvent<{ text: string }>).detail.text); });
  } catch (e) { if (ticket === generation) { channel?.close(); status.value = 'disconnected'; failure.value = vncError(e); } }
}
function schedule() { stop(); if (document.hidden) return; status.value = 'connecting'; timer = setTimeout(() => { void connect(); }, props.delay || 0); }
function visibility() { if (document.hidden) { stop(); status.value = 'disconnected'; } else schedule(); }
async function remoteClipboard(text: string) {
  clipboardText.value = text;
  try { if (!navigator.clipboard?.writeText) throw new Error(); await navigator.clipboard.writeText(text); }
  catch { clipboardOpen.value = true; }
}
async function focusClipboard() {
  if (!controlled.value || !navigator.clipboard?.readText || !navigator.permissions) return;
  try {
    const permission = await navigator.permissions.query({ name: 'clipboard-read' as globalThis.PermissionName });
    if (permission.state === 'granted' && controlled.value && status.value === 'connected') rfb?.clipboardPasteFrom(await navigator.clipboard.readText());
  } catch { /* The explicit paste action remains available if permission is absent. */ }
}
async function paste() {
  try { if (!navigator.clipboard?.readText) throw new Error(); const text = await navigator.clipboard.readText(); rfb?.clipboardPasteFrom(text); }
  catch { clipboardText.value = ''; clipboardOpen.value = true; }
}
function sendClipboard() { if (controlled.value && status.value === 'connected') rfb?.clipboardPasteFrom(clipboardText.value); clipboardOpen.value = false; }
function keys() {
  if (!rfb || !controlled.value) return;
  const combo = specialKeys.find(k => k.id === special.value)!;
  if (combo.id === 'cad') rfb.sendCtrlAltDel();
  else { combo.modifiers.forEach(k => rfb!.sendKey(k, undefined, true)); rfb.sendKey(combo.key); [...combo.modifiers].reverse().forEach(k => rfb!.sendKey(k, undefined, false)); }
}
async function screenshot() {
  const client = rfb; if (!client) return;
  try {
    const blob = await new Promise<globalThis.Blob | null>(resolve => client.toBlob(resolve, 'image/png'));
    if (!blob) throw new Error();
    const path = await vnc.saveScreenshot(props.desktop.name, new Uint8Array(await blob.arrayBuffer()));
    if (path) workspace.notify(t('vnc.screenshotSaved'), path);
  } catch { workspace.notify(t('vnc.screenshotError'), undefined, true); }
}
function canvasClick() { if (props.tile && !controlled.value) emit('open'); else rfb?.focus(); }
watch(controlled, value => { if (rfb) rfb.viewOnly = !value; });
// A refreshed desktop object must not bypass the staggered connection timer.
watch([() => props.desktop.updated_at, () => props.quality, () => props.compression], () => { void connect(); });
onMounted(() => { document.addEventListener('visibilitychange', visibility); schedule(); });
onBeforeUnmount(() => { disposed = true; document.removeEventListener('visibilitychange', visibility); stop(); });
</script>
<template>
  <article class="vnc-screen" :class="{ 'vnc-tile': tile, 'vnc-controlled': tile && controlled }" :data-testid="`vnc-screen-${desktop.id}`">
    <header class="vnc-screen-header"><div class="vnc-screen-title"><strong>{{ desktop.name }}</strong><span class="vnc-status" :class="status" role="status"><Circle v-if="status !== 'disconnected'" :size="10" /><TriangleAlert v-else :size="12" />{{ t(`vnc.${status}`) }}</span></div><div class="vnc-screen-actions"><UiButton v-if="tile" iconOnly :aria-label="`${t('vnc.open')} ${desktop.name}`" :title="t('vnc.open')" @click="emit('open')"><Maximize2 :size="15" /></UiButton><UiButton v-if="status === 'disconnected'" :label="t(tile ? 'vnc.retry' : 'vnc.reconnect')" @click="connect"><RefreshCw :size="14" />{{ t(tile ? 'vnc.retry' : 'vnc.reconnect') }}</UiButton></div></header>
    <div v-if="message" class="vnc-error" role="alert"><p>{{ message }}</p><UiButton v-if="failure?.editable" :label="t('vnc.editConnection')" @click="emit('edit')" /></div>
    <div v-if="!tile" class="vnc-toolbar"><label class="vnc-keys"><Keyboard :size="16" /><span class="sr-only">{{ t('vnc.special') }}</span><span class="select-control"><select v-model="special" :aria-label="t('vnc.special')"><option v-for="key in specialKeys" :key="key.id" :value="key.id">{{ key.id.startsWith('f') ? t('vnc.functionKey', { n: key.id.slice(1) }) : t(`vnc.${key.id}`) }}</option></select></span></label><UiButton :disabled="status !== 'connected'" :label="t('vnc.sendKeys')" @click="keys" /><UiButton :disabled="status !== 'connected'" @click="paste"><ClipboardPaste :size="16" />{{ t('vnc.paste') }}</UiButton><UiButton :disabled="status !== 'connected'" @click="screenshot"><Camera :size="16" />{{ t('vnc.screenshot') }}</UiButton></div>
    <div class="vnc-canvas-wrap"><div ref="target" class="vnc-canvas" :aria-label="desktop.name" @click.capture="canvasClick" @focusin="focusClipboard"></div><button v-if="tile && !controlled" class="vnc-open-overlay" :aria-label="`${t('vnc.open')} ${desktop.name}`" @click="emit('open')"></button></div>
    <footer v-if="tile" class="vnc-tile-footer"><span>{{ t(controlled ? 'vnc.controlling' : 'vnc.viewOnly') }}</span><UiButton :aria-pressed="!!control" :disabled="status !== 'connected'" @click="emit('control')"><MousePointer2 :size="14" />{{ t('vnc.control') }}</UiButton></footer>
    <p v-if="!tile" class="vnc-focus-hint">{{ t('vnc.focusHint') }}</p>
    <Modal v-if="clipboardOpen" :baseZIndex="1400" :title="t('vnc.clipboard')" @close="clipboardOpen = false"><p>{{ t('vnc.clipboardHint') }}</p><label class="field"><span>{{ t('vnc.clipboardText') }}</span><textarea v-model="clipboardText" rows="5" /></label><template #footer><UiButton :label="t('app.close')" @click="clipboardOpen = false" /><UiButton v-if="controlled" primary :disabled="status !== 'connected'" :label="t('vnc.send')" @click="sendClipboard" /></template></Modal>
  </article>
</template>
