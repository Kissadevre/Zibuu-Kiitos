import type { LogFavorite, LogFavoriteInput, SystemUnit, UnitAction } from '../bindings';
import { uiId } from '../utils/ui';
import { canConfirmUnit, validLogPath } from '../utils/system';
export function createSystemMock(checkSudo: (host: string) => void, audit: (host: string, target: string, ok: boolean, action: string, detail?: string, module?: string) => void) {
  const byHost = new Map<string, SystemUnit[]>(), favorites: LogFavorite[] = [];
  function fail(code: string, detail = ''): never { throw { code, detail }; }
  function units(host: string) {
    if (host === 'db-02') fail('systemd_missing');
    if (!byHost.has(host)) byHost.set(host, [
      ['nginx.service', 'Servidor web nginx', 'active', 'running', 'enabled', false],
      ['backup.service', 'Respaldo nocturno', 'failed', 'failed', 'enabled', false],
      ['worker.service', 'Procesador de tareas', 'inactive', 'dead', 'disabled', false],
      ['ssh.service', 'Acceso SSH al servidor', 'active', 'running', 'enabled', true],
      ['openvpn@belial.service', 'VPN de administración', 'active', 'running', 'enabled', true],
      ['docker.service', 'Motor de contenedores Docker', 'active', 'running', 'enabled', true],
      ['systemd-journald.service', 'Registro del sistema', 'active', 'running', 'static', false],
      ['legacy.service', 'Servicio antiguo enmascarado', 'inactive', 'dead', 'masked', false],
    ].map(([name, description, active, sub, fileState, critical]) => ({ name: name as string, description: description as string, load: fileState === 'masked' ? 'masked' : 'loaded', active: active as string, sub: sub as string, unit_file_state: fileState as string, critical: critical as boolean })));
    return byHost.get(host)!;
  }
  const commands = new Set(['system_units', 'system_unit_status', 'system_unit_action', 'log_favorites', 'log_favorite_save', 'log_favorite_delete']);
  async function call(command: string, args: Record<string, unknown>) {
    const a = <T>(key: string) => args[key] as T, host = a<string>('hostId');
    switch (command) {
      case 'system_units': return units(host).map(u => ({ ...u }));
      case 'system_unit_status': {
        const unit = units(host).find(u => u.name === a('unit')); if (!unit) fail('not_found');
        return `● ${unit.name} - ${unit.description}\n   Loaded: ${unit.load}; ${unit.unit_file_state}\n   Active: ${unit.active} (${unit.sub})\n   Host: ${host}\n${unit.active === 'failed' ? '   Process: ExecStart exited, status=1/FAILURE\n   ERROR No se pudo completar la tarea ficticia.' : '   INFO Servicio ficticio listo.'}`;
      }
      case 'system_unit_action': {
        const unit = units(host).find(u => u.name === a('unit')); if (!unit) fail('not_found');
        const action = a<UnitAction>('action');
        if (!canConfirmUnit(unit, action, a<string>('confirm'))) fail('confirm_required');
        if (host === 'web-02') checkSudo(host);
        if (unit.unit_file_state === 'masked' || (unit.name === 'worker.service' && action === 'reload')) { audit(host, unit.name, false, action, 'Unit cannot be reloaded.', 'system'); fail('system_command', 'Unit cannot be reloaded.'); }
        if (action === 'enable' || action === 'disable') unit.unit_file_state = action === 'enable' ? 'enabled' : 'disabled';
        else if (action === 'stop') { unit.active = 'inactive'; unit.sub = 'dead'; }
        else { unit.active = 'active'; unit.sub = 'running'; }
        audit(host, unit.name, true, action, '', 'system'); return;
      }
      case 'log_favorites': return favorites.filter(f => f.host_id === host).map(f => ({ ...f }));
      case 'log_favorite_save': {
        const input = a<LogFavoriteInput>('input'); if (!validLogPath(input.path)) fail('invalid');
        const normalized = { ...input, path: input.path.trim(), label: input.label.trim() };
        let favorite = favorites.find(f => f.host_id === host && f.path === normalized.path);
        if (favorite) Object.assign(favorite, normalized);
        else { favorite = { ...normalized, id: uiId(), host_id: host, created_at: Date.now() }; favorites.push(favorite); }
        return { ...favorite };
      }
      case 'log_favorite_delete': { const index = favorites.findIndex(f => f.id === a('id')); if (index >= 0) favorites.splice(index, 1); return; }
    }
  }
  return { handles: (command: string) => commands.has(command), call };
}
