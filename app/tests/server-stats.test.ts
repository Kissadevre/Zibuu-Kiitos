import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createApp, defineComponent, nextTick, type App } from 'vue';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { installMock } from '../src/mock/backend';
import { system, vault, type ServerStats } from '../src/api';
import { useWorkspace } from '../src/stores/workspace';
import { useSystem } from '../src/stores/system';
import { useServerStats } from '../src/stores/serverStats';
import { useServerOverview } from '../src/composables/useServerOverview';
import { diskSeverity, historyPoints, HISTORY_MS, memoryUsed, networkTotal } from '../src/utils/serverStats';
import HostServerStats from '../src/components/HostServerStats.vue';
import { i18n } from '../src/i18n';
let mounted: App | undefined, root: HTMLDivElement, panel: ReturnType<typeof useServerOverview>;
let pinia: ReturnType<typeof createPinia>, sample: ServerStats;
const flush = async () => { await vi.advanceTimersByTimeAsync(0); await nextTick(); };
function deferred<T>() { let resolve!: (value: T) => void; const promise = new Promise<T>(yes => { resolve = yes; }); return { promise, resolve }; }
async function mountPanel() {
  mounted = createApp(defineComponent({ setup() { panel = useServerOverview(); return () => null; } })).use(pinia);
  mounted.mount(root); await flush();
}
beforeEach(async () => {
  vi.useFakeTimers(); sessionStorage.clear(); window.history.replaceState({}, '', '/?scenario=workspace');
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('visible');
  vi.stubGlobal('matchMedia', vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() })));
  pinia = createPinia(); setActivePinia(pinia); await installMock(); await useWorkspace().initialize();
  sample = (await system.stats('web-01'))!;
  useWorkspace().go('system'); useSystem().hostId = 'web-01';
  root = document.createElement('div'); document.body.append(root);
});
afterEach(() => { mounted?.unmount(); mounted = undefined; root.remove(); vi.restoreAllMocks(); vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); vi.unstubAllGlobals(); });
describe('server overview request lifecycle', () => {
  it('does not load services and schedules only after a slow request ends, including manual refresh', async () => {
    const slow = deferred<ServerStats | null>(), read = vi.spyOn(system, 'stats').mockReturnValueOnce(slow.promise).mockResolvedValue(sample), services = vi.spyOn(system, 'units');
    await mountPanel(); expect(read).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(20000); await panel.refresh(); expect(read).toHaveBeenCalledTimes(1);
    slow.resolve(sample); await flush(); await vi.advanceTimersByTimeAsync(4999); expect(read).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1); expect(read).toHaveBeenCalledTimes(2); expect(services).not.toHaveBeenCalled();
  });
  it.each(['tab', 'module', 'workspace', 'window', 'lock', 'disabled', 'unmount'] as const)('stops while hidden by %s and drops late results', async reason => {
    const slow = deferred<ServerStats | null>(), read = vi.spyOn(system, 'stats').mockReturnValue(slow.promise);
    await mountPanel();
    const w = useWorkspace();
    if (reason === 'tab') useSystem().tab = 'logs';
    if (reason === 'module') w.module = 'hosts';
    if (reason === 'workspace') { w.tabs.push({ id: 'other', kind: 'hosts', title: 'Hosts' }); w.activeId = 'other'; }
    if (reason === 'window') { vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden'); document.dispatchEvent(new Event('visibilitychange')); }
    if (reason === 'lock') w.vault.unlocked = false;
    if (reason === 'disabled') w.settings!.disabled_modules.push('system');
    if (reason === 'unmount') { mounted!.unmount(); mounted = undefined; }
    slow.resolve(sample); await flush(); await vi.advanceTimersByTimeAsync(60000);
    expect(read).toHaveBeenCalledTimes(1); expect(useServerStats().entries['web-01']?.data).toBeUndefined();
  });
  it('does not make another host wait for a slow one, and drops the late answer', async () => {
    const slow = deferred<ServerStats | null>(), read = vi.spyOn(system, 'stats').mockReturnValueOnce(slow.promise).mockResolvedValue({ ...sample, hostname: 'api-01' });
    await mountPanel(); useSystem().hostId = 'api-01'; await flush();
    expect(read).toHaveBeenCalledTimes(2); expect(read).toHaveBeenLastCalledWith('api-01', false);
    expect(panel.entry.value?.data?.hostname).toBe('api-01');
    slow.resolve(sample); await flush();
    expect(panel.entry.value?.data?.hostname).toBe('api-01'); expect(useServerStats().entries['web-01']?.data).toBeUndefined();
  });
  it('coming back to a slow host waits for its request instead of adding another', async () => {
    const slow = deferred<ServerStats | null>(), read = vi.spyOn(system, 'stats').mockImplementation(host => host === 'web-01' && !done ? slow.promise : Promise.resolve(sample));
    let done = false;
    await mountPanel(); useSystem().hostId = 'api-01'; await flush(); useSystem().hostId = 'web-01'; await flush();
    const calls = () => read.mock.calls.filter(([host]) => host === 'web-01').length;
    expect(calls()).toBe(1);
    done = true; slow.resolve(sample); await flush(); expect(calls()).toBe(2);
  });
  it('keeps and dates data on error, stops across tab changes, and retries explicitly', async () => {
    const read = vi.spyOn(system, 'stats').mockResolvedValueOnce(sample).mockRejectedValueOnce({ code: 'stats_failed', detail: 'denied' }).mockResolvedValue(sample);
    await mountPanel(); const at = panel.entry.value!.at;
    await vi.advanceTimersByTimeAsync(5000); expect(panel.entry.value).toMatchObject({ data: sample, at, error: 'stats_failed', detail: 'denied' });
    await vi.advanceTimersByTimeAsync(60000); useSystem().tab = 'logs'; useSystem().tab = 'overview'; await flush(); expect(read).toHaveBeenCalledTimes(2);
    await panel.refresh(); expect(read).toHaveBeenCalledTimes(3); expect(panel.entry.value!.error).toBe('');
    expect(panel.entry.value!.samples.at(-1)!.gap).toBe(true);
  });
  it('pauses, resumes, respects interval changes, and never reports polling as user activity', async () => {
    const read = vi.spyOn(system, 'stats').mockResolvedValue(sample), touch = vi.spyOn(vault, 'touch');
    await mountPanel(); panel.paused.value = true; await vi.advanceTimersByTimeAsync(60000); expect(read).toHaveBeenCalledTimes(1);
    panel.paused.value = false; await flush(); expect(read).toHaveBeenCalledTimes(2);
    useWorkspace().settings!.stats_interval_secs = 2; await flush(); expect(read).toHaveBeenCalledTimes(3);
    await vi.advanceTimersByTimeAsync(2000); expect(read).toHaveBeenCalledTimes(4); expect(touch).not.toHaveBeenCalled();
  });
  it('retains bounded history across unmounts, draws gaps and clears it on lock', async () => {
    vi.spyOn(system, 'stats').mockResolvedValue(sample); await mountPanel(); await vi.advanceTimersByTimeAsync(HISTORY_MS + 30000);
    const stats = useServerStats(), samples = panel.entry.value!.samples;
    expect(samples.length).toBeLessThanOrEqual(121); expect(samples[0]!.at).toBeGreaterThanOrEqual(Date.now() - HISTORY_MS);
    mounted!.unmount(); mounted = undefined; await vi.advanceTimersByTimeAsync(10000); await mountPanel();
    expect(panel.entry.value!.samples.length).toBeGreaterThan(1); expect(historyPoints(panel.entry.value!.samples, 'cpu', Date.now()).some(p => p[1] === null)).toBe(true);
    useWorkspace().vault.unlocked = false; expect(stats.entries).toEqual({});
  });
});
describe('server metrics and host preview', () => {
  it('uses total minus available, accepts zero and guards missing values, thresholds and gaps', () => {
    expect(memoryUsed(sample)).toBe(sample.memory!.total - sample.memory!.available);
    expect(memoryUsed({ ...sample, memory: null })).toBeNull(); expect(networkTotal({ ...sample, network: [] })).toBeNull();
    expect(diskSeverity(79, null)).toBe(''); expect(diskSeverity(80, 20)).toBe('warning'); expect(diskSeverity(0, 90)).toBe('danger');
    const points = [{ at: 1, cpu: 0, memory: null, network: 0, gap: false }, { at: HISTORY_MS + 10, cpu: 30, memory: 1, network: 2, gap: true }];
    expect(historyPoints(points, 'cpu', HISTORY_MS + 10)).toEqual([[HISTORY_MS + 9, null], [HISTORY_MS + 10, 30]]);
  });
  it('host preview reads onlyConnected once, refreshes explicitly and opens the selected full overview', async () => {
    const read = vi.spyOn(system, 'stats').mockResolvedValue(null);
    mounted = createApp(HostServerStats, { hostId: 'api-01' }).use(pinia).use(i18n); mounted.mount(root); await flush();
    expect(read).toHaveBeenCalledExactlyOnceWith('api-01', true); expect(root.textContent).toContain('Conecta al host para ver su estado');
    await vi.advanceTimersByTimeAsync(60000); expect(read).toHaveBeenCalledTimes(1);
    root.querySelector<HTMLButtonElement>('button[aria-label="Actualizar resumen"]')!.click(); await flush(); expect(read).toHaveBeenLastCalledWith('api-01', true);
    [...root.querySelectorAll('button')].find(b => b.textContent?.includes('Ver resumen completo'))!.click(); await flush();
    expect(useSystem().hostId).toBe('api-01'); expect(useSystem().tab).toBe('overview'); expect(useWorkspace().activeTab?.kind).toBe('system');
  });
});
