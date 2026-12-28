import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isBackendError } from '../api';
import { useSystem } from '../stores/system';
import { useServerStats } from '../stores/serverStats';
import { useWorkspace } from '../stores/workspace';

export function useServerOverview() {
  const workspace = useWorkspace(), system = useSystem(), stats = useServerStats();
  const paused = ref(false), loading = ref(false), visible = ref(document.visibilityState === 'visible');
  const interval = computed(() => Math.min(60, Math.max(2, workspace.settings?.stats_interval_secs ?? 5)));
  const entry = computed(() => stats.entries[system.hostId]);
  const active = computed(() => !!system.hostId && system.tab === 'overview' && workspace.activeTab?.kind === 'system' && workspace.module === 'system' && workspace.vault.unlocked && workspace.isEnabled('system') && visible.value);
  let timer: ReturnType<typeof setTimeout> | undefined, generation = 0, disposed = false;
  function stop(host = system.hostId) {
    generation++; clearTimeout(timer); timer = undefined; loading.value = false;
    if (stats.entries[host]) stats.entries[host]!.gap = true;
  }
  async function refresh(manual = false) {
    if (!active.value || disposed || loading.value || (!manual && (paused.value || entry.value?.error))) return;
    clearTimeout(timer);
    const host = system.hostId, ticket = generation;
    const valid = () => !disposed && ticket === generation && active.value && host === system.hostId;
    loading.value = true;
    try {
      const result = await stats.read(host, false, valid);
      if (!valid()) return;
      if (result) stats.accept(host, result, interval.value);
      else if (result === null) throw { code: 'stats_failed', detail: '' };
    } catch (error) {
      if (!valid()) return;
      const e = stats.entry(host); e.error = isBackendError(error) ? error.code : 'stats_failed'; e.detail = isBackendError(error) ? error.detail : String(error); e.gap = true;
    } finally {
      if (valid()) {
        loading.value = false;
        if (!paused.value && !entry.value?.error) timer = setTimeout(() => void refresh(), interval.value * 1000);
      }
    }
  }
  watch(() => [system.hostId, active.value, paused.value, interval.value] as const, (_, previous) => {
    stop(previous?.[0]); stats.prune();
    if (active.value && !paused.value) void refresh();
  }, { immediate: true, flush: 'sync' });
  function visibility() { visible.value = document.visibilityState === 'visible'; }
  onMounted(() => document.addEventListener('visibilitychange', visibility));
  onBeforeUnmount(() => { disposed = true; stop(); document.removeEventListener('visibilitychange', visibility); });
  return { entry, paused, loading, interval, refresh: () => refresh(true) };
}
