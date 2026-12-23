import { afterEach, describe, expect, it, vi } from 'vitest';
import { clearMocks } from '@tauri-apps/api/mocks';
import { installMock } from '../src/mock/backend';
import { system, server } from '../src/api';
import type { SystemUnit } from '../src/bindings';
import { filterUnits, unitCounts, unitActions, canConfirmUnit, validLogPath, validLogTarget, validUnitName, validContainerName } from '../src/utils/system';
const unit = (name: string, active = 'active', fileState = 'enabled', critical = false, sub = active === 'active' ? 'running' : 'dead'): SystemUnit => ({ name, active, sub, unit_file_state: fileState, critical, description: 'Servicio de pruebas', load: fileState === 'masked' ? 'masked' : 'loaded' });
afterEach(() => { vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); });
describe('system services', () => {
  it('combines filters, searches name and description, prioritizes failures and counts all units', () => {
    const rows = [unit('web.service'), unit('worker.service', 'inactive', 'disabled'), unit('backup.service', 'failed'), unit('oneshot.service', 'active', 'static', false, 'exited')];
    expect(filterUnits(rows).map(u => u.name)).toEqual(['backup.service', 'oneshot.service', 'web.service', 'worker.service']);
    expect(filterUnits(rows, 'WEB pruebas', 'running', 'enabled').map(u => u.name)).toEqual(['web.service']);
    expect(filterUnits(rows, '', 'inactive', 'disabled').map(u => u.name)).toEqual(['worker.service']);
    expect(filterUnits(rows, '', 'failed', 'disabled')).toEqual([]);
    expect(filterUnits(rows, 'no existe')).toEqual([]);
    expect(unitCounts(rows)).toEqual({ total: 4, failed: 1, running: 1 });
  });
  it('offers actions appropriate to active, failed, disabled, static and masked states', () => {
    expect(unitActions(unit('a'))).toEqual(['stop', 'restart', 'reload', 'disable']);
    expect(unitActions(unit('b', 'failed', 'disabled'))).toEqual(['start', 'enable']);
    expect(unitActions(unit('c', 'inactive', 'masked'))).toEqual([]);
    expect(unitActions(unit('d', 'active', 'static', false, 'exited'))).toEqual(['stop', 'restart']);
    expect(unitActions(unit('e', 'inactive', 'enabled-runtime'))).toEqual(['start', 'disable']);
  });
  it('requires an exact name only for disruptive actions on critical units', () => {
    const ssh = unit('ssh.service', 'active', 'enabled', true);
    for (const action of ['stop', 'restart', 'disable'] as const) {
      for (const typed of ['', 'ssh', 'SSH.service', 'ssh.service ']) expect(canConfirmUnit(ssh, action, typed)).toBe(false);
      expect(canConfirmUnit(ssh, action, ssh.name)).toBe(true);
    }
    for (const action of ['start', 'reload', 'enable'] as const) expect(canConfirmUnit(ssh, action, '')).toBe(true);
    expect(canConfirmUnit(unit('nginx.service'), 'stop', '')).toBe(true);
  });
  it('validates file paths and journal/container identifiers before opening streams', () => {
    expect(validLogPath('/var/log/app error.log')).toBe(true); expect(validLogPath('relative.log')).toBe(false); expect(validLogPath('/bad\0path')).toBe(false);
    expect(validLogTarget('openvpn@belial.service')).toBe(true); expect(validLogTarget('tienda-web-1')).toBe(true); expect(validLogTarget('-x')).toBe(false); expect(validLogTarget('a;echo')).toBe(false);
    expect(validUnitName(String.raw`systemd-fsck@dev-disk-by\x2duuid-1.service`)).toBe(true); expect(validUnitName('a/b')).toBe(false);
    expect(validContainerName('ns/web')).toBe(true); expect(validContainerName(String.raw`a\b`)).toBe(false);
  });
  it('mock respects critical confirmation, sudo, per-host state, audit and favorites contract', async () => {
    vi.useFakeTimers(); window.history.replaceState({}, '', '/?scenario=workspace'); await installMock();
    await expect(system.units('db-02')).rejects.toMatchObject({ code: 'systemd_missing' });
    await expect(system.unitAction('web-01', 'ssh.service', 'stop', 'wrong')).rejects.toMatchObject({ code: 'confirm_required' });
    await system.unitAction('web-01', 'ssh.service', 'stop', 'ssh.service');
    expect((await system.units('web-01')).find(u => u.name === 'ssh.service')?.active).toBe('inactive');
    expect((await system.units('api-01')).find(u => u.name === 'ssh.service')?.active).toBe('active');
    await expect(system.unitAction('web-02', 'worker.service', 'start', null)).rejects.toMatchObject({ code: 'sudo_password_required' });
    await server.sudoSetPassword('web-02', ['Ficticia', 'Sudo', '2026'].join('-'), false); await system.unitAction('web-02', 'worker.service', 'start', null);
    expect(await system.unitStatus('web-02', 'worker.service')).toContain('active (running)');
    expect((await server.auditList({ host_id: 'web-01', module: 'system', ok: true, text: 'ssh', limit: 100 })).map(e => e.action)).toEqual(['stop']);
    const first = await system.saveLogFavorite('web-01', { label: 'Aplicación', path: '/var/log/app.log', sudo: false });
    const edited = await system.saveLogFavorite('web-01', { label: 'Errores', path: '/var/log/app.log', sudo: true }); expect(edited.id).toBe(first.id);
    expect(await system.logFavorites('web-01')).toHaveLength(1); expect(await system.logFavorites('api-01')).toEqual([]);
    await system.deleteLogFavorite(first.id); expect(await system.logFavorites('web-01')).toEqual([]);
  });
});
