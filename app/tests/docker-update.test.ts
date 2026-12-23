import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { createApp, nextTick, type App } from 'vue';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { docker, logs, server } from '../src/api';
import { installMock } from '../src/mock/backend';
import { useSudo } from '../src/stores/sudo';
import { useDocker, type ComposeUpdateInput } from '../src/stores/docker';
import { i18n } from '../src/i18n';
import DockerUpdate from '../src/components/DockerUpdate.vue';
vi.mock('../src/components/UiButton.vue', () => ({ default: { props: ['label'], template: '<button><slot>{{ label }}</slot></button>' } }));
vi.mock('../src/components/Modal.vue', () => ({ default: { template: '<section role="dialog"><slot /><slot name="footer" /></section>' } }));
let mounted: App | undefined, root: HTMLDivElement;
const input: ComposeUpdateInput = { hostId: 'web-01', project: 'tienda', directory: '/srv/tienda', files: ['/srv/tienda/compose.yaml'], sudo: false };
beforeEach(async () => {
  vi.useFakeTimers(); setActivePinia(createPinia()); window.history.replaceState({}, '', '/?scenario=workspace'); await installMock(); root = document.createElement('div'); document.body.append(root);
});
afterEach(() => { mounted?.unmount(); mounted = undefined; root.remove(); useDocker().$dispose(); vi.restoreAllMocks(); vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); });
async function flush() { await vi.advanceTimersByTimeAsync(0); await nextTick(); }
async function mount() { mounted = createApp(DockerUpdate).use(i18n); mounted.mount(root); await flush(); }
it('handles output and completion emitted before composeUpdate returns its id', async () => {
  vi.spyOn(docker, 'composeUpdate').mockImplementationOnce(async (_host, _project, _dir, _files, _sudo, output) => {
    output(new TextEncoder().encode('web Pulled\n'));
    await emit('logs://end', { stream_id: 'fast', code: 0, error: null, detail: null }); return 'fast';
  });
  await useDocker().startUpdate(input); await mount(); expect(root.textContent).toContain('Actualización completada'); expect(root.textContent).toContain('web Pulled'); expect(root.textContent).toContain('Código de salida: 0');
});
it('recovers sudo errors delivered through the stream end event and retries once', async () => {
  const start = vi.spyOn(docker, 'composeUpdate').mockImplementationOnce(async () => {
    await emit('logs://end', { stream_id: 'needs-access', code: null, error: 'sudo_password_required', detail: '' }); return 'needs-access';
  }).mockResolvedValueOnce('retry');
  await useDocker().startUpdate({ ...input, hostId: 'web-02', sudo: true }); expect(useSudo().current?.hostId).toBe('web-02');
  await useSudo().submit(['Ficticia', 'Sudo', '2026'].join('-'), false); await flush(); expect(start).toHaveBeenCalledTimes(2);
  await emit('logs://end', { stream_id: 'retry', code: 0, error: null, detail: null }); await flush(); expect(useDocker().update?.status).toBe('completed'); expect(useSudo().current).toBeUndefined();
});
it('keeps an opening stream alive when its display unmounts', async () => {
  let resolve!: (id: string) => void;
  vi.spyOn(docker, 'composeUpdate').mockReturnValueOnce(new Promise(yes => { resolve = yes; })); const stop = vi.spyOn(logs, 'stop');
  const opening = useDocker().startUpdate(input); await mount(); mounted!.unmount(); mounted = undefined; resolve('late'); await opening;
  expect(stop).not.toHaveBeenCalled(); expect(useDocker().update?.streamId).toBe('late');
});
it('preserves output through display unmount, completes in the background and renders the final result on return', async () => {
  const stop = vi.spyOn(logs, 'stop'); await useDocker().startUpdate(input); await mount(); await vi.advanceTimersByTimeAsync(600);
  const firstOutput = useDocker().update!.output; expect(firstOutput).toContain('Descargando imágenes');
  mounted!.unmount(); mounted = undefined; await vi.advanceTimersByTimeAsync(4500);
  expect(stop).not.toHaveBeenCalled(); expect(useDocker().update).toMatchObject({ status: 'completed', code: 0 });
  await mount(); expect(root.textContent).toContain(firstOutput); expect(root.textContent).toContain('Actualización finalizada'); expect(root.textContent).toContain('Código de salida: 0');
});
it('only explicitly stopping calls logs.stop, retains output and records cancellation', async () => {
  const state = useDocker(), stop = vi.spyOn(logs, 'stop'); state.hostId = input.hostId; await state.startUpdate(input); await vi.advanceTimersByTimeAsync(600);
  expect(state.selectHost('web-02')).toBe(false); expect(state.hostId).toBe('web-01'); state.clearUpdate(); expect(state.updating).toBe(true);
  await state.stopUpdate(); expect(stop).toHaveBeenCalledTimes(1); expect(state.update?.status).toBe('stopped'); expect(state.update?.output).toContain('Descargando imágenes');
  const audit = await server.auditList({ host_id: 'web-01', module: 'docker', text: 'tienda', ok: false, limit: 100 }); expect(audit).toHaveLength(1); expect(audit[0]?.detail).toBe('cancelled by the user');
  expect(state.selectHost('web-02')).toBe(true); expect(state.update?.status).toBe('stopped');
});
it('reports nonzero stream exits as failures and includes the final code', async () => {
  vi.spyOn(docker, 'composeUpdate').mockResolvedValueOnce('failure'); await useDocker().startUpdate(input);
  await emit('logs://end', { stream_id: 'failure', code: 17, error: null, detail: null }); await mount(); expect(root.textContent).toContain('La actualización falló'); expect(root.textContent).toContain('Código de salida: 17');
});
it('vault reset discards state and ignores late bytes/end events without calling stop', async () => {
  let send!: (bytes: Uint8Array) => void;
  vi.spyOn(docker, 'composeUpdate').mockImplementationOnce(async (_h, _p, _d, _f, _s, output) => { send = output; return 'locked'; }); const stop = vi.spyOn(logs, 'stop');
  const state = useDocker(); await state.startUpdate(input); state.resetAccess(); send(new TextEncoder().encode('stale')); await emit('logs://end', { stream_id: 'locked', code: 0, error: null, detail: null });
  expect(state.update).toBeUndefined(); expect(stop).not.toHaveBeenCalled();
});
