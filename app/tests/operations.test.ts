import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { installMock } from '../src/mock/backend';
import { useWorkspace } from '../src/stores/workspace';
import { useOperations } from '../src/stores/operations';
import { connectionSummary } from '../src/utils/hosts';
import { terminalExitBuffer } from '../src/utils/terminal';
import { conflictAnswer, cronResult, modeToRwx, parseOctal, recentSlots } from '../src/utils/operations';
import * as api from '../src/api';
beforeEach(async () => { vi.useFakeTimers(); sessionStorage.clear(); window.history.replaceState({}, '', '/?scenario=workspace'); vi.stubGlobal('matchMedia', vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() }))); setActivePinia(createPinia()); await installMock(); });
afterEach(() => { vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); vi.unstubAllGlobals(); });
describe('review regressions and UI contracts', () => {
    it('resolves host > identity > nearest group username, including inherited identities', async () => {
        const s = useWorkspace();
        await s.initialize();
        const host = { ...s.hosts[0], username: null, identity_id: null, auth_method: null, group_id: 'web' };
        const identities = [{ ...s.identities[0], id: 'prod', username: 'identidad' }];
        expect(connectionSummary(host, s.groups, identities).username).toBe('identidad');
        expect(connectionSummary({ ...host, username: 'host' }, s.groups, identities).username).toBe('host');
        expect(connectionSummary({ ...host, auth_method: 'agent' }, s.groups, identities).username).toBe('operador');
        expect(connectionSummary(host, s.groups, []).username).toBe('operador');
        expect(connectionSummary({ ...host, group_id: null }, s.groups, []).username).toBe('root');
    });
    it('applies an exit received before open resolves and never treats that handle as connected', () => {
        const apply = vi.fn(), buffer = terminalExitBuffer(apply);
        buffer.begin();
        buffer.receive({ session_id: 'other', code: 8 });
        buffer.receive({ session_id: 'dead', code: 0 });
        expect(apply).not.toHaveBeenCalled();
        expect(buffer.attach('dead')).toBe(false);
        expect(apply).toHaveBeenCalledExactlyOnceWith({ session_id: 'dead', code: 0 });
        buffer.begin();
        expect(buffer.attach('new')).toBe(true);
        buffer.receive({ session_id: 'dead', code: 1 });
        expect(apply).toHaveBeenCalledTimes(1);
        buffer.receive({ session_id: 'new', code: null });
        expect(apply).toHaveBeenCalledTimes(2);
    });
    it('encodes conflict decisions exactly as the prompt contract and unblocks the transfer', async () => {
        const o = useOperations(), s = useWorkspace();
        await s.initialize();
        await o.start();
        expect(conflictAnswer('overwrite_if_newer', true)).toEqual({ kind: 'conflict', decision: { policy: 'overwrite_if_newer', apply_to_all: true } });
        const ids = await api.sftp.transfer('local', ['/home/operador/proyecto/config.json'], 'web-01', '/var/www/app', 'ask');
        await vi.advanceTimersByTimeAsync(100);
        expect(o.conflicts).toHaveLength(1);
        await api.app.answerPrompt(o.conflicts[0].request_id, conflictAnswer('overwrite', true));
        await vi.advanceTimersByTimeAsync(9000);
        expect(o.transfers[ids[0]].state).toBe('done');
        o.stop();
    });
    it('clears cron dates after invalid_cron, accepts an empty manual schedule, and surfaces unrelated failures', async () => {
        const valid = await cronResult('0 2 * * *', api.automations.cronPreview);
        expect(valid.times).toHaveLength(3);
        expect(valid.error).toBe('');
        expect(await cronResult('invalid', api.automations.cronPreview)).toEqual({ times: [], error: 'invalid_cron' });
        const preview = vi.fn();
        expect(await cronResult('', preview)).toEqual({ times: [], error: '' });
        expect(preview).not.toHaveBeenCalled();
        await expect(cronResult('* * * * *', () => Promise.reject({ code: 'locked', detail: '' }))).rejects.toMatchObject({ code: 'locked' });
    });
    it('converts permission octals including special bits and rejects partial or invalid octals', () => {
        for (const [octal, text] of [['644', 'rw-r--r--'], ['755', 'rwxr-xr-x'], ['000', '---------'], ['4755', 'rwsr-xr-x'], ['1777', 'rwxrwxrwt'], ['2644', 'rw-r-Sr--']])
            expect(modeToRwx(parseOctal(octal))).toBe(text);
        for (const invalid of ['77', '888', '644x', '0o644', '12345', ''])
            expect(parseOctal(invalid)).toBeNull();
        expect(modeToRwx(null)).toBe('—');
    });
    it('keeps missing check intervals as no-data slots rather than a failure or a success', () => {
        const now = Date.now(), rows = [{ ts_ms: now - 180000, status: 'up', latency_ms: 10, message: '' }, { ts_ms: now, status: 'down', latency_ms: null, message: '' }];
        expect(recentSlots(rows, 60, 4, now)).toEqual(['up', 'unknown', 'unknown', 'down']);
    });
    it('pauses background refresh while locked and suppresses a late locked response without toasts', async () => {
        const s = useWorkspace();
        await s.initialize();
        const o = useOperations();
        await o.start();
        await o.refresh();
        await s.lock();
        const list = vi.spyOn(api.monitors, 'list');
        await o.refresh();
        expect(list).not.toHaveBeenCalled();
        await s.run(() => api.forwards.status());
        expect(s.notices).toEqual([]);
        o.stop();
        list.mockRestore();
    });
    it('keeps new monitor secrets write-only when editing and an empty value preserves the saved secret', async () => {
        const s = useWorkspace();
        await s.initialize();
        const config = { kind: 'snmp' as const, host: '192.0.2.10', port: 161, community: 'fictional-community', oid: '1.3.6.1.2.1.1.1.0', expected: null };
        const input = { name: 'Router', host_id: null, group_name: 'Pruebas', config, secret: null, clear_secret: false, interval_secs: 60, timeout_secs: 5, retries: 1, retry_interval_secs: 3, enabled: true, reminder_minutes: null, channel_ids: [] };
        const saved = await api.monitors.save(null, input);
        expect(saved.has_secret).toBe(true);
        expect(JSON.stringify(saved)).not.toContain('fictional-community');
        const edited = await api.monitors.save(saved.id, { ...input, config: { ...config, community: '' } });
        expect(edited.has_secret).toBe(true);
    });
    it('captures output and host events emitted before automation_run resolves and finishes both hosts', async () => {
        const s = useWorkspace();
        await s.initialize();
        const o = useOperations();
        await o.start();
        const id = await api.automations.run('deploy-web', { servicio: 'nginx' });
        expect(Object.keys(o.runHosts[id])).toHaveLength(2);
        await vi.advanceTimersByTimeAsync(4000);
        expect(Object.values(o.runHosts[id]).every(h => h.status === 'ok' && h.output.includes('nginx activo'))).toBe(true);
        expect(o.finished[id].status).toBe('ok');
        o.stop();
    });
});

it('publishes a completed mock copy in the destination directory',async()=>{
 const s=useWorkspace();await s.initialize();const ids=await api.sftp.transfer('local',['/home/operador/proyecto/README.md'],'web-01','/var/www/app','ask');await vi.advanceTimersByTimeAsync(9000);expect((await api.sftp.history()).find(log=>log.id===ids[0])?.status).toBe('done');expect((await api.sftp.list('web-01','/var/www/app')).some(entry=>entry.name==='README.md')).toBe(true);
});
it('checks updates once at startup and silently ignores a network error',async()=>{
 const s=useWorkspace();await s.initialize();const o=useOperations(),check=vi.spyOn(api.updates,'check').mockRejectedValue({code:'update',detail:'Red ficticia no disponible'});await o.startupUpdate();await o.startupUpdate();expect(check).toHaveBeenCalledTimes(1);expect(s.notices).toEqual([]);check.mockRestore();
});
