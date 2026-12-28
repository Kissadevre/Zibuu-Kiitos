<script setup lang="ts">
import { formatNumber } from '../utils/locale';
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Terminal, UsersRound, Activity, X } from 'lucide-vue-next';
import { minecraft, isBackendError } from '../api';
import type { MinecraftServerView, MinecraftStatus } from '../bindings';
import { CommandHistory, commandSuggestions, mergeCompletions, parseMinecraft, vanillaCommands } from '../utils/minecraft';
import UiButton from './UiButton.vue';
import LogViewer from './LogViewer.vue';
const props = defineProps<{ server: MinecraftServerView }>();
const emit = defineEmits<{ edit: []; close: [] }>();
const { t, te } = useI18n();
const input = ref(''), commands = ref(mergeCompletions(vanillaCommands)), commandBusy = ref(false), completionBusy = ref(false), statusBusy = ref(false), historyBusy = ref(false), status = ref<MinecraftStatus>(), statusError = ref(''), commandError = ref(''), completionError = ref(''), historyError = ref('');
const output = ref<{ command: string; answer: ReturnType<typeof parseMinecraft> }[]>([]), viewport = ref<HTMLElement>(), inputEl = ref<HTMLInputElement>();
let history = new CommandHistory([]), disposed = false, poll: ReturnType<typeof setInterval> | undefined;
const suggestions = computed(() => commandSuggestions(input.value, commands.value).slice(0, 8));
const logSource = computed(() => ({ kind: 'file' as const, path: props.server.log_file!, sudo: props.server.log_sudo }));
function errorCode(e: unknown) { const code = isBackendError(e) ? e.code : 'io'; return te(`errors.${code}`) ? code : 'io'; }
const connectionError = computed(() => commandError.value || statusError.value || completionError.value || historyError.value);
const canEditError = computed(() => ['rcon_auth', 'rcon_password_required', 'rcon_io', 'rcon_timeout'].includes(connectionError.value));
async function loadHistory() { try { const entries = await minecraft.history(props.server.id); if (!disposed) { history = new CommandHistory(entries); historyError.value = ''; } } catch (e) { if (!disposed) historyError.value = errorCode(e); } }
async function complete(refresh = false) {
  if (completionBusy.value) return;
  completionBusy.value = true; completionError.value = '';
  try { const values = await minecraft.completions(props.server.id, refresh); if (!disposed) commands.value = mergeCompletions(vanillaCommands, values); }
  catch (e) { if (!disposed) completionError.value = errorCode(e); } finally { if (!disposed) completionBusy.value = false; }
}
async function refreshStatus() {
  if (disposed || document.hidden || statusBusy.value) return;
  statusBusy.value = true;
  try { const value = await minecraft.status(props.server.id); if (!disposed) { status.value = value; statusError.value = ''; } }
  catch (e) { if (!disposed) { status.value = undefined; statusError.value = errorCode(e); } } finally { if (!disposed) statusBusy.value = false; }
}
function visibility() { clearInterval(poll); poll = undefined; if (!document.hidden && !disposed) { void refreshStatus(); poll = setInterval(() => void refreshStatus(), 10000); } }
async function send() {
  const command = input.value.trim().replace(/^\//, ''); if (!command || commandBusy.value) return;
  input.value = ''; commandBusy.value = true; commandError.value = '';
  const entry = { command, answer: [] as ReturnType<typeof parseMinecraft> }; output.value.push(entry);
  if (output.value.length > 500) output.value.shift();
  try { const answer = await minecraft.command(props.server.id, command); if (!disposed) output.value[output.value.length - 1]!.answer = parseMinecraft(answer); }
  catch (e) { if (!disposed) { commandError.value = errorCode(e); output.value[output.value.length - 1]!.answer = parseMinecraft(t(`errors.${commandError.value}`)); } }
  finally { if (!disposed) { commandBusy.value = false; await loadHistory(); await nextTick(); if (viewport.value) viewport.value.scrollTop = viewport.value.scrollHeight; inputEl.value?.focus(); } }
}
function choose(command: string) { input.value = `${input.value.startsWith('/') ? '/' : ''}${command} `; inputEl.value?.focus(); }
function key(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === 'ArrowUp' || event.key === 'ArrowDown') { event.preventDefault(); input.value = history.navigate(event.key === 'ArrowUp' ? -1 : 1, input.value); }
  if (event.key === 'Tab' && !event.shiftKey && suggestions.value.length) { event.preventDefault(); choose(suggestions.value[0]!); }
}
async function clearHistory() {
  if (historyBusy.value) return; historyBusy.value = true;
  try { await minecraft.clearHistory(props.server.id); if (!disposed) { history = new CommandHistory([]); historyError.value = ''; } }
  catch (e) { if (!disposed) historyError.value = errorCode(e); } finally { if (!disposed) historyBusy.value = false; }
}
function tpsClass(value: number) { return value >= 19.5 ? 'healthy' : value >= 15 ? 'degraded' : 'low'; }
onMounted(() => { void loadHistory(); void complete(); document.addEventListener('visibilitychange', visibility); visibility(); });
onBeforeUnmount(() => { disposed = true; clearInterval(poll); document.removeEventListener('visibilitychange', visibility); });
</script>
<template>
  <section class="minecraft-console-view" :aria-label="`${t('minecraft.console')} · ${server.name}`">
    <header class="minecraft-console-heading"><div><h2><Terminal :size="20" />{{ server.name }}</h2><span class="mono muted">{{ server.rcon_host }}:{{ server.rcon_port }} · {{ t(`minecraft.${server.mode}`) }}</span></div><div class="actions"><UiButton :label="t('minecraft.editConnection')" @click="emit('edit')" /><UiButton iconOnly :aria-label="t('minecraft.closeConsole')" @click="emit('close')"><X :size="16" /></UiButton></div></header>
    <p class="callout minecraft-audit">{{ t('minecraft.audit') }}</p>
    <div v-if="connectionError" class="callout warning" role="alert">{{ t(`errors.${connectionError}`) }} <button v-if="canEditError" class="plain text-link" @click="emit('edit')">{{ t('minecraft.editConnection') }}</button></div>
    <div class="minecraft-workspace">
      <section class="minecraft-rcon" :aria-label="t('minecraft.console')">
        <div class="minecraft-console-tools"><strong>{{ t('minecraft.console') }}</strong><UiButton :label="t('minecraft.refreshCommands')" :loading="completionBusy" @click="complete(true)" /><UiButton :label="t('minecraft.clearHistory')" :disabled="commandBusy || historyBusy" @click="clearHistory" /></div>
        <div ref="viewport" class="minecraft-output" role="log" aria-live="polite" tabindex="0" :aria-label="t('minecraft.console')"><p v-if="!output.length" class="muted">{{ t('minecraft.welcome') }}</p><div v-for="(entry, i) in output" :key="i" class="minecraft-entry"><div class="minecraft-command">&gt; {{ entry.command }}</div><div class="minecraft-answer"><span v-for="(span, j) in entry.answer" :key="j" :class="[span.color ? `mc-color-${span.color}` : '', { 'mc-bold': span.bold, 'mc-italic': span.italic, 'mc-underline': span.underline, 'mc-strike': span.strike }]">{{ span.text }}</span></div></div></div>
        <form class="minecraft-input" @submit.prevent="send"><label class="grow"><span class="sr-only">{{ t('minecraft.command') }}</span><input ref="inputEl" v-model="input" :placeholder="t('minecraft.commandHint')" :disabled="commandBusy" autocomplete="off" spellcheck="false" aria-describedby="mc-keyboard" @keydown="key" /></label><UiButton primary type="submit" :label="t('minecraft.send')" :disabled="!input.trim() || commandBusy" :loading="commandBusy" /></form>
        <div v-if="suggestions.length" class="minecraft-suggestions" role="group" :aria-label="t('minecraft.suggestions')"><button v-for="command in suggestions" :key="command" @click="choose(command)">{{ command }}</button></div>
        <footer class="minecraft-input-help"><span id="mc-keyboard">{{ t('minecraft.keyboard') }}</span><span role="status">{{ t('minecraft.commandsReady', { count: commands.length }) }}</span></footer>
      </section>
      <aside class="card minecraft-status" :aria-label="t('minecraft.performance')"><header><h3><Activity :size="17" />{{ t('minecraft.performance') }}</h3><UiButton :label="t('minecraft.refreshStatus')" :loading="statusBusy" @click="refreshStatus" /></header><p class="muted">{{ t('minecraft.polling') }}</p><h3><UsersRound :size="17" />{{ t('minecraft.players') }} <strong data-testid="mc-online">{{ status?.online ?? '—' }} / {{ status?.max ?? '—' }}</strong></h3><ul v-if="status?.players.length" class="minecraft-players"><li v-for="player in status.players" :key="player">{{ player }}</li></ul><p v-else class="muted">{{ status?.online === 0 ? t('minecraft.noPlayers') : t('app.unknown') }}</p><h3>{{ t('minecraft.tps') }}</h3><div v-if="status?.tps.length" class="minecraft-tps"><div v-for="(value, i) in status.tps.slice(0, 3)" :key="i" :class="`mc-tps-${tpsClass(value)}`"><span>{{ t('minecraft.minute', { count: [1, 5, 15][i] }) }}</span><strong>{{ formatNumber(value, { minimumFractionDigits: 2, maximumFractionDigits: 2 }) }}</strong><small>{{ t(`minecraft.${tpsClass(value)}`) }}</small></div></div><p v-else class="muted">{{ t('minecraft.noStatus') }}</p><div v-if="status?.mspt" class="minecraft-mspt"><h3>{{ t('minecraft.mspt') }}</h3><p>{{ parseMinecraft(status.mspt).map(s => s.text).join('') }}</p></div></aside>
      <section class="minecraft-log"><h3>{{ t('minecraft.log') }}</h3><p class="muted">{{ t('minecraft.logHint') }}</p><LogViewer v-if="server.host_id && server.log_file" :host-id="server.host_id" :source="logSource" /><p v-else class="callout">{{ t('minecraft.noLog') }}</p></section>
    </div>
  </section>
</template>
