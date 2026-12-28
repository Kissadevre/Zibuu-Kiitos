<script setup lang="ts">
import { lowerCase } from '../utils/locale';
import { computed, nextTick, onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { logs, events, isBackendError, type LogSource, type LogStreamEnd } from '../api';
import { useSudo } from '../stores/sudo';
import { LogBuffer, logLevel } from '../utils/logs';
import UiButton from './UiButton.vue';
const props = defineProps<{ hostId: string; source: LogSource }>();
const { t } = useI18n(), sudo = useSudo();
const lines = ref<string[]>([]), paused = ref(false), query = ref(''), ended = ref(''), error = ref(''), starting = ref(false), viewport = ref<HTMLElement>(), scrollTop = ref(0), follow = ref(true);
const filtered = computed(() => lines.value.filter(line => lowerCase(line).includes(lowerCase(query.value))));
// Render only the visible window; retain/export all 10 000 buffered lines.
const offset = computed(() => Math.max(0, Math.floor(scrollTop.value / 24) - 10));
const visible = computed(() => filtered.value.slice(offset.value, offset.value + 100));
let buffer = new LogBuffer(), stream: string | undefined, unlisten: (() => void) | undefined, disposed = false, generation = 0, currentRecovery = false;
const early = new Map<string, LogStreamEnd>();
async function refresh() {
  if (paused.value || disposed) return;
  lines.value = buffer.snapshot();
  if (follow.value) { await nextTick(); if (viewport.value) viewport.value.scrollTop = viewport.value.scrollHeight; }
}
function onScroll() { const el = viewport.value; if (el) { scrollTop.value = el.scrollTop; follow.value = el.scrollHeight - el.scrollTop - el.clientHeight < 48; } }
async function stop() { const id = stream; stream = undefined; if (id) await logs.stop(id).catch(() => {}); }
async function handleEnd(event: LogStreamEnd, recovering: boolean) {
  buffer.finish(); void refresh(); stream = undefined;
  if (event.error && ['sudo_password_required', 'sudo_wrong_password'].includes(event.error) && !recovering) {
    let attempted = false;
    try {
      await sudo.run(props.hostId, async () => { if (!attempted) { attempted = true; throw { code: event.error!, detail: event.detail || '' }; } if (!disposed) await start(true); });
    } catch (e) { if (!disposed) error.value = isBackendError(e) ? e.code : 'io'; }
  } else {
    error.value = event.error || '';
    ended.value = event.detail || t('logs.ended', { code: event.code ?? '—' });
  }
}
async function start(recovering = false) {
  const ticket = ++generation;
  await stop(); if (disposed || ticket !== generation) return;
  starting.value = true; currentRecovery = recovering; error.value = ''; ended.value = ''; early.clear();
  buffer = new LogBuffer(); lines.value = []; scrollTop.value = 0;
  try {
    const id = await sudo.run(props.hostId, () => logs.start(props.hostId, props.source, 500, bytes => { if (!disposed && ticket === generation) { buffer.push(bytes); void refresh(); } }));
    if (disposed || ticket !== generation) { await logs.stop(id); return; }
    stream = id;
    const event = early.get(id); early.clear(); if (event) void handleEnd(event, recovering);
  } catch (e) { if (!disposed && ticket === generation) error.value = isBackendError(e) ? e.code : 'io'; }
  finally { if (ticket === generation) starting.value = false; }
}
function download() {
  const url = URL.createObjectURL(new window.Blob([buffer.snapshot().join('\n')], { type: 'text/plain;charset=utf-8' }));
  const a = document.createElement('a'); a.href = url; a.download = 'kiitos-logs.txt'; a.click(); setTimeout(() => URL.revokeObjectURL(url), 1000);
}
watch(paused, value => { if (!value) void refresh(); });
watch(query, () => { scrollTop.value = 0; if (viewport.value) viewport.value.scrollTop = 0; });
onMounted(async () => {
  unlisten = await events.onLogStreamEnd(event => {
    if (disposed) return;
    if (event.stream_id === stream) void handleEnd(event, currentRecovery);
    else if (starting.value && early.size < 20) early.set(event.stream_id, event);
  });
  if (disposed) { unlisten(); return; }
  await start();
});
watch(() => [props.hostId, JSON.stringify(props.source)], () => { if (unlisten) void start(); });
onBeforeUnmount(() => { disposed = true; generation++; unlisten?.(); void stop(); });
</script>
<template>
  <section class="log-viewer" :aria-label="t('logs.title')">
    <header class="log-toolbar"><UiButton :label="t(paused ? 'logs.resume' : 'logs.pause')" :aria-pressed="paused" @click="paused = !paused" /><label class="grow"><span class="sr-only">{{ t('logs.search') }}</span><input v-model="query" :placeholder="t('logs.search')" /></label><UiButton :label="t('logs.export')" :disabled="!lines.length" @click="download" /><UiButton :label="t('app.retry')" :disabled="starting" @click="start()" /></header>
    <p v-if="error" class="callout warning" role="alert">{{ t(`errors.${error}`) }}</p>
    <p v-if="ended" role="status" class="log-end">{{ ended }}</p>
    <div ref="viewport" class="log-lines" role="region" tabindex="0" :aria-label="t('logs.content')" @scroll="onScroll">
      <div :style="{ height: `${offset * 24}px` }" />
      <div v-for="(line, i) in visible" :key="offset + i" class="log-line" :class="`log-${logLevel(line)}`"><span aria-hidden="true">{{ offset + i + 1 }}</span>{{ line }}</div>
      <div :style="{ height: `${Math.max(0, filtered.length - offset - visible.length) * 24}px` }" />
      <p v-if="!filtered.length" class="empty-inline">{{ t(starting ? 'app.loading' : 'logs.empty') }}</p>
    </div>
    <footer class="editor-status"><span>{{ t('logs.count', { count: lines.length }) }}</span><span>{{ t(paused ? 'logs.paused' : 'logs.live') }}</span><span>{{ t('logs.limit') }}</span></footer>
  </section>
</template>
