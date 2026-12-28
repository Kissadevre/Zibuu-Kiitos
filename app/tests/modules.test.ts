import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { installMock } from '../src/mock/backend';
import { useWorkspace } from '../src/stores/workspace';
import { useOperations } from '../src/stores/operations';
import { useDocker } from '../src/stores/docker';
import { optionalModules } from '../src/utils/navigation';
import * as api from '../src/api';

beforeEach(async () => {
  vi.useFakeTimers(); sessionStorage.clear(); window.history.replaceState({}, '', '/?scenario=workspace');
  vi.stubGlobal('matchMedia', vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() })));
  setActivePinia(createPinia()); await installMock();
});
afterEach(() => { vi.restoreAllMocks(); vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); vi.unstubAllGlobals(); });

describe('optional modules', () => {
  it('closes module and VNC tabs, keeps dirty editors and terminals, and protects all navigation entries', async () => {
    const s = useWorkspace(); await s.initialize();
    for (const module of optionalModules) s.go(module);
    s.connect(null); s.openEditor('web-01', '/config.json');
    const editor = s.activeTab!; editor.dirty = true;
    s.openVnc('office', 'Office'); s.openVnc('office', 'Mosaic', true);
    await s.saveSettings({ ...s.settings!, disabled_modules: [...optionalModules, 'hosts', 'settings'] });
    expect(s.activeTab?.kind).toBe('settings');
    expect(s.tabs.map(tab => tab.kind).sort()).toEqual(['editor', 'hosts', 'settings', 'terminal']);
    expect(s.tabs.find(tab => tab.id === editor.id)?.dirty).toBe(true);
    for (const module of optionalModules) { s.go(module); expect(s.activeTab?.kind).toBe('hosts'); }
    s.openVnc('office', 'Office'); expect(s.activeTab?.kind).toBe('hosts');
    expect(s.isEnabled('hosts')).toBe(true); expect(s.isEnabled('settings')).toBe(true);
    await s.saveSettings({ ...s.settings!, disabled_modules: [] });
    s.go('monitoring'); expect(s.activeTab?.kind).toBe('monitoring');
  });
  it('empties disabled live data, rejects late results and events, and resumes on re-enable', async () => {
    const s = useWorkspace(); await s.initialize(); const o = useOperations(); await o.start(); await o.refresh();
    const snapshot = [...o.monitors], problem = o.problems[0]!;
    let resolve!: (value: typeof snapshot) => void;
    const list = vi.spyOn(api.monitors, 'list').mockImplementationOnce(() => new Promise(r => { resolve = r; }));
    const problems = vi.spyOn(api.zabbix, 'problems');
    const pending = o.refresh();
    await s.saveSettings({ ...s.settings!, disabled_modules: ['monitoring', 'zabbix'] });
    expect(o.monitors).toEqual([]); expect(o.problems).toEqual([]);
    resolve(snapshot); await pending;
    await emit('zabbix://problems', problem);
    await emit('monitor://result', { monitor_id: snapshot[0]!.monitor.id, status: 'down', ts_ms: Date.now(), latency_ms: null, message: 'late' });
    const before = [list.mock.calls.length, problems.mock.calls.length];
    await o.refresh(); await o.refresh();
    expect([list.mock.calls.length, problems.mock.calls.length]).toEqual(before);
    expect(o.monitors).toEqual([]); expect(o.problems).toEqual([]);
    await s.saveSettings({ ...s.settings!, disabled_modules: [] }); await o.refresh();
    expect(o.monitors.length).toBeGreaterThan(0); expect(o.problems.length).toBeGreaterThan(0); o.stop();
  });
  it('blocks disabling active transfers, Compose updates and automation runs without saving settings', async () => {
    const s = useWorkspace(); await s.initialize(); const o = useOperations(); await o.start();
    const save = vi.spyOn(api.app, 'saveSettings');
    vi.spyOn(api.sftp, 'active').mockResolvedValue(1);
    await expect(s.saveSettings({ ...s.settings!, disabled_modules: ['sftp'] })).rejects.toThrow('transferencias');
    const docker = useDocker();
    docker.update = { hostId: 'web-01', project: 'app', directory: '/app', files: [], sudo: false, output: '', status: 'updating', code: null, error: '', detail: '', stopping: false };
    await expect(s.saveSettings({ ...s.settings!, disabled_modules: ['docker'] })).rejects.toThrow('Docker Compose');
    const run = await api.automations.run('deploy-web', { servicio: 'nginx' });
    expect(s.disableReason('automations')).toContain('automatizaciones');
    await expect(s.saveSettings({ ...s.settings!, disabled_modules: ['automations'] })).rejects.toThrow('automatizaciones');
    expect(save).not.toHaveBeenCalled();
    await api.automations.cancel(run); expect(o.runningAutomations).toBe(false); o.stop();
  });
});
