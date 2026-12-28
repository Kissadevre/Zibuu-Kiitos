import { reactive, watch } from 'vue';
import { defineStore } from 'pinia';
import { system, type ServerStats } from '../api';
import { useWorkspace } from './workspace';
import { HISTORY_MS, samplePoint, type StatsPoint } from '../utils/serverStats';
export type StatsEntry = { data?: ServerStats; at?: number; samples: StatsPoint[]; gap: boolean; error: string; detail: string };
export const useServerStats = defineStore('serverStats', () => {
  const workspace = useWorkspace(), entries = reactive<Record<string, StatsEntry>>({});
  const pending = new Map<string, Promise<ServerStats | null>>();
  function entry(host: string) {
    return entries[host] ??= { samples: [], gap: true, error: '', detail: '' };
  }
  function prune(now = Date.now()) {
    for (const e of Object.values(entries)) e.samples = e.samples.filter(p => p.at >= now - HISTORY_MS);
  }
  function accept(host: string, data: ServerStats, interval: number) {
    const e = entry(host), now = Date.now();
    prune(now);
    e.samples.push(samplePoint(data, now, e.gap || (!!e.at && now - e.at > interval * 2000 + 1000)));
    e.data = data; e.at = now; e.gap = false; e.error = ''; e.detail = '';
  }
  // One request per host, also across tab changes and unmounts. Another host
  // does not wait: this one may be slow or asking for a password.
  async function read(host: string, onlyConnected: boolean, valid: () => boolean) {
    while (pending.has(host)) { try { await pending.get(host); } catch { /* The owner displays the error. */ } }
    if (!valid()) return undefined;
    const request = system.stats(host, onlyConnected); pending.set(host, request);
    try { return await request; } finally { if (pending.get(host) === request) pending.delete(host); }
  }
  function clear() { for (const host of Object.keys(entries)) delete entries[host]; }
  watch(() => workspace.vault.unlocked, unlocked => { if (!unlocked) clear(); }, { flush: 'sync' });
  return { entries, entry, accept, prune, read, clear };
});
