import { computed, onScopeDispose, ref } from 'vue';
import { defineStore } from 'pinia';
import { docker, events, logs, isBackendError, type LogStreamEnd } from '../api';
import { useSudo } from './sudo';
import { LogBuffer } from '../utils/logs';

export interface ComposeUpdateInput { hostId: string; hostName?: string; project: string; directory: string; files: string[]; sudo: boolean }
export interface ComposeUpdate extends ComposeUpdateInput {
  streamId?: string;
  output: string;
  status: 'updating' | 'completed' | 'stopped' | 'failed';
  code: number | null;
  error: string;
  detail: string;
  stopping: boolean;
}
export const useDocker = defineStore('docker', () => {
  const hostId = ref(''), sudoHosts = ref<Record<string, boolean>>({});
  const update = ref<ComposeUpdate>();
  const updating = computed(() => update.value?.status === 'updating');
  const access = useSudo();
  let buffer = new LogBuffer(), generation = 0, starting = false, recovery = false, disposed = false;
  let listener: Promise<void> | undefined, unlisten: (() => void) | undefined;
  const early = new Map<string, LogStreamEnd>();
  function current(run: ComposeUpdate, ticket: number) { return update.value === run && generation === ticket; }
  function finish(run: ComposeUpdate) { buffer.finish(); run.output = buffer.snapshot().join('\n'); run.streamId = undefined; }
  function fail(run: ComposeUpdate, e: unknown) { finish(run); run.status = 'failed'; run.error = isBackendError(e) ? e.code : 'docker_command'; }
  async function end(event: LogStreamEnd) {
    const run = update.value, ticket = generation; if (!run || run.status !== 'updating') return;
    finish(run);
    if (event.error && ['sudo_password_required', 'sudo_wrong_password'].includes(event.error) && !recovery) {
      recovery = true; let attempted = false;
      try {
        await access.run(run.hostId, async () => {
          if (!current(run, ticket)) throw { code: 'cancelled', detail: '' };
          if (!attempted) { attempted = true; throw { code: event.error!, detail: event.detail || '' }; }
          await open(run, ticket);
        });
      } catch (e) { if (current(run, ticket)) fail(run, e); }
      return;
    }
    run.status = event.error === 'cancelled' ? 'stopped' : !event.error && event.code === 0 ? 'completed' : 'failed';
    run.error = event.error === 'cancelled' ? '' : event.error || ''; run.detail = event.error === 'cancelled' ? '' : event.detail || ''; run.code = event.code;
  }
  function listen() {
    if (!listener) listener = events.onLogStreamEnd(event => {
      if (disposed) return;
      if (event.stream_id === update.value?.streamId) void end(event);
      else if (starting && early.size < 20) early.set(event.stream_id, event);
    }).then(dispose => { if (disposed) dispose(); else unlisten = dispose; }).catch(e => { listener = undefined; throw e; });
    return listener;
  }
  async function open(run: ComposeUpdate, ticket: number) {
    starting = true; early.clear(); buffer = new LogBuffer(); run.output = '';
    try {
      const id = await access.run(run.hostId, () => {
        if (!current(run, ticket)) throw { code: 'cancelled', detail: '' };
        return docker.composeUpdate(run.hostId, run.project, run.directory, run.files, run.sudo, bytes => {
          if (current(run, ticket)) { buffer.push(bytes); run.output = buffer.snapshot().join('\n'); }
        });
      });
      if (!current(run, ticket)) return; // Vault lock already cancels remote streams.
      run.streamId = id;
      const event = early.get(id); early.clear(); if (event) void end(event);
    } finally { if (current(run, ticket)) starting = false; }
  }
  async function startUpdate(input: ComposeUpdateInput) {
    if (updating.value) throw { code: 'busy', detail: '' };
    const ticket = ++generation; recovery = false;
    update.value = { ...input, files: [...input.files], output: '', status: 'updating', code: null, error: '', detail: '', stopping: false };
    const run = update.value;
    try { await listen(); if (current(run, ticket)) await open(run, ticket); }
    catch (e) { if (current(run, ticket)) fail(run, e); }
  }
  async function stopUpdate() {
    const run = update.value; if (!run?.streamId || run.status !== 'updating' || run.stopping) return;
    run.stopping = true; run.error = '';
    try {
      await logs.stop(run.streamId);
      if (update.value === run && run.status === 'updating') { finish(run); run.status = 'stopped'; }
    } catch (e) { if (update.value === run) run.error = isBackendError(e) ? e.code : 'docker_command'; }
    finally { run.stopping = false; }
  }
  function clearUpdate() { if (!updating.value) update.value = undefined; }
  function selectHost(id: string) { if (updating.value && id !== hostId.value) return false; hostId.value = id; return true; }
  function resetAccess() { generation++; starting = false; early.clear(); update.value = undefined; buffer = new LogBuffer(); sudoHosts.value = {}; }
  onScopeDispose(() => { disposed = true; generation++; unlisten?.(); });
  return { hostId, sudoHosts, update, updating, startUpdate, stopUpdate, clearUpdate, selectHost, resetAccess };
});
