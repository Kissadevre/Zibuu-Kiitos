import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createApp, nextTick, type App } from 'vue';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { installMock } from '../src/mock/backend';
import { docker, server, type DockerContainer } from '../src/api';
import { groupContainers, formatPercent, barPercent, containerStats } from '../src/utils/docker';
import { useDocker } from '../src/stores/docker';
import { useDockerOverview } from '../src/composables/useDockerOverview';

const container = (name: string, project: string | null, state = 'running', dir: string | null = null): DockerContainer => ({ id: name, name, image: 'nginx:alpine', state, status: 'Up (healthy)', ports: '8080->80', created: '', compose_project: project, compose_service: name, compose_dir: dir, compose_files: dir ? [`${dir}/compose.yaml`] : [] });
describe('Docker grouping and metrics', () => {
  it('groups projects before standalone containers and retains metadata hidden by filters', () => {
    const rows = [container('cache', null), container('api', 'tienda'), container('db', 'tienda', 'exited', '/srv/tienda'), container('job', 'almacen')];
    expect(groupContainers(rows).map(g => g.project)).toEqual(['almacen', 'tienda', null]);
    const filtered = groupContainers(rows, 'api', true);
    expect(filtered).toHaveLength(1); expect(filtered[0]?.containers.map(c => c.name)).toEqual(['api']);
    expect(filtered[0]).toMatchObject({ directory: '/srv/tienda', files: ['/srv/tienda/compose.yaml'] });
    expect(groupContainers(rows, 'TIENDA nginx', true)[0]?.containers).toHaveLength(1);
    expect(groupContainers(rows, 'no coincide')).toEqual([]);
  });
  it('formats Spanish metrics without hiding multi-core CPU and bounds visual bars', () => {
    expect(formatPercent(125.25)).toBe('125,3 %'); expect(barPercent(125.25)).toBe(100);
    for (const value of [undefined, NaN, Infinity]) { expect(formatPercent(value)).toBe('—'); expect(barPercent(value)).toBe(0); }
    expect(formatPercent(-1)).toBe('0 %'); expect(barPercent(-1)).toBe(0);
    const c = container('long-container-id', null), sample = { id: 'long', name: 'other', cpu_percent: 2, mem_percent: 3, mem_usage: '2MiB / 1GiB', net_io: '', block_io: '' };
    expect(containerStats(c, [sample])).toBe(sample); c.state = 'exited'; expect(containerStats(c, [sample])).toBeUndefined();
  });
});

let mounted: App | undefined;
beforeEach(async () => { vi.useFakeTimers(); setActivePinia(createPinia()); window.history.replaceState({}, '', '/?scenario=workspace'); await installMock(); });
afterEach(() => { mounted?.unmount(); mounted = undefined; vi.restoreAllMocks(); vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); });
async function mountOverview() {
  useDocker().hostId = 'web-01';
  let view!: ReturnType<typeof useDockerOverview>;
  mounted = createApp({ setup() { view = useDockerOverview(); return () => null; } });
  mounted.mount(document.createElement('div')); await vi.advanceTimersByTimeAsync(0); await nextTick(); return view;
}
describe('Docker host polling lifecycle', () => {
  it('polls every five seconds while visible and stops on unmount', async () => {
    const stats = vi.spyOn(docker, 'stats'); const view = await mountOverview(); expect(stats).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(4999); expect(stats).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1); expect(stats).toHaveBeenCalledTimes(2); expect(view.samples.value.length).toBe(3);
    mounted!.unmount(); mounted = undefined; await vi.advanceTimersByTimeAsync(15000); expect(stats).toHaveBeenCalledTimes(2);
  });
  it('pauses when the document is hidden, resumes when visible and skips inaccessible hosts', async () => {
    const stats = vi.spyOn(docker, 'stats'); await mountOverview();
    const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden'); document.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(15000); expect(stats).toHaveBeenCalledTimes(1);
    visibility.mockReturnValue('visible'); document.dispatchEvent(new Event('visibilitychange')); await vi.advanceTimersByTimeAsync(0); expect(stats).toHaveBeenCalledTimes(2);
    useDocker().hostId = ''; await nextTick(); await vi.advanceTimersByTimeAsync(6000); expect(stats).toHaveBeenCalledTimes(2);
    useDocker().hostId = 'db-02'; await nextTick(); await vi.advanceTimersByTimeAsync(6000); expect(stats).toHaveBeenCalledTimes(2);
    useDocker().hostId = 'web-02'; await nextTick(); await vi.advanceTimersByTimeAsync(6000); expect(stats).toHaveBeenCalledTimes(2);
  });
  it('discards a slow sample from a previous host', async () => {
    let resolve!: (rows: Awaited<ReturnType<typeof docker.stats>>) => void;
    vi.spyOn(docker, 'stats').mockReturnValueOnce(new Promise(yes => { resolve = yes; }));
    const view = await mountOverview(); useDocker().hostId = 'db-02'; await nextTick(); await vi.advanceTimersByTimeAsync(0);
    resolve([{ id: 'old', name: 'old', cpu_percent: 99, mem_percent: 99, mem_usage: '', net_io: '', block_io: '' }]); await vi.advanceTimersByTimeAsync(0);
    expect(view.overview.value?.available).toBe(false); expect(view.samples.value).toEqual([]);
  });
  it('mock actions, access requirements and stats follow the typed contract', async () => {
    expect((await docker.overview('web-02', false)).needs_sudo).toBe(true);
    await expect(docker.overview('web-02', true)).rejects.toMatchObject({ code: 'sudo_password_required' });
    await server.sudoSetPassword('web-02', ['Ficticia', 'Sudo', '2026'].join('-'), false);
    expect((await docker.overview('web-02', true)).containers).toHaveLength(6);
    await docker.projectAction('web-02', 'tienda', 'stop', true);
    expect((await docker.overview('web-02', true)).containers.filter(c => c.compose_project).every(c => c.state === 'exited')).toBe(true);
    await docker.containerAction('web-02', 'tienda-web-1', 'start', true);
    expect((await docker.stats('web-02', true)).map(s => s.name)).toContain('tienda-web-1');
  });
});
