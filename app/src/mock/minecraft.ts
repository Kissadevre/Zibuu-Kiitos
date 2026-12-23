import type { MinecraftServerInput, MinecraftServerView } from '../bindings';
import { uiId } from '../utils/ui';
import { sensitiveCommand } from '../utils/minecraft';
export function createMinecraftMock(audit: (host: string, target: string, ok: boolean, action: string, detail?: string, module?: string) => void, empty = false) {
  type Saved = { servers: MinecraftServerView[]; passwords: Record<string, string>; histories: Record<string, string[]> };
  const make = (id: string, name: string, mode: string, has_password: boolean): MinecraftServerView => ({ id, name, mode, has_password, host_id: mode === 'ssh' ? 'web-01' : null, rcon_host: '127.0.0.1', rcon_port: 25575, server_dir: mode === 'ssh' ? '/srv/paper' : '', log_path: '', log_file: mode === 'ssh' ? '/srv/paper/logs/latest.log' : null, log_sudo: false, created_at: Date.now(), updated_at: Date.now() });
  const fixturePassword = ['Ficticia', 'Rcon', '2026'].join('-');
  let saved: Saved;
  try { saved = JSON.parse(sessionStorage.getItem('kiitos-mock-minecraft') || 'null'); } catch { saved = null as unknown as Saved; }
  saved ||= { servers: [make('paper', 'Paper · Supervivencia', 'ssh', true), make('no-password', 'Creativo · Sin contraseña', 'direct', false), make('wrong-password', 'Pruebas · Contraseña incorrecta', 'direct', true)], passwords: { paper: fixturePassword, 'wrong-password': ['Ficticia', 'Incorrecta'].join('-') }, histories: { paper: ['list', 'tps'] } };
  if (empty) saved = { servers: [], passwords: {}, histories: {} };
  const completions: Record<string, string[]> = {}, ticks: Record<string, number> = {};
  const persist = () => sessionStorage.setItem('kiitos-mock-minecraft', JSON.stringify(saved));
  const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value));
  function fail(code: string): never { throw { code, detail: '' }; }
  function get(id: string) { const server = saved.servers.find(s => s.id === id); if (!server) fail('not_found'); return server; }
  function connect(id: string) {
    const server = get(id);
    if (!server.has_password) fail('rcon_password_required');
    if (saved.passwords[id] !== fixturePassword) fail('rcon_auth');
    if (server.rcon_host === 'timeout.example') fail('rcon_timeout');
    if (server.rcon_host === 'offline.example') fail('rcon_io');
    return server;
  }
  function help(page: string) { return page === '2' ? '§6---- Ayuda: página 2/2 ----\n§e/essentials:home §f- Volver a casa\n§e/luckperms §f- Permisos\n§e/spark §f- Rendimiento' : '§6---- Ayuda: página 1/2 ----\n§e/list §f- Jugadores\n§e/tps §f- Rendimiento\n§e/say §f- Anuncio\n§e/help 2 §f- Más comandos'; }
  async function call(cmd: string, args: Record<string, unknown>) {
    const a = <T>(key: string) => args[key] as T, id = a<string>('serverId');
    switch (cmd) {
      case 'mc_list': return clone(saved.servers);
      case 'mc_save': {
        const input = a<MinecraftServerInput>('input'), editId = a<string | null>('id');
        if (!input.name.trim() || !['ssh', 'direct'].includes(input.mode) || (input.mode === 'ssh' && !input.host_id) || !Number.isInteger(input.rcon_port) || input.rcon_port < 1 || input.rcon_port > 65535) fail('invalid');
        let server = editId ? get(editId) : undefined;
        if (!server) { server = make(uiId(), input.name, input.mode, false); saved.servers.push(server); }
        const { password, ...fields } = input;
        Object.assign(server, fields, { updated_at: Math.max(Date.now(), server.updated_at + 1), log_file: input.log_path || (input.server_dir ? `${input.server_dir.replace(/\/$/, '')}/logs/latest.log` : null) });
        if (password) { saved.passwords[server.id] = password; server.has_password = true; }
        persist(); return clone(server);
      }
      case 'mc_delete': { const target = a<string>('id'); saved.servers = saved.servers.filter(s => s.id !== target); delete saved.passwords[target]; delete saved.histories[target]; delete completions[target]; persist(); return; }
      case 'mc_history': get(id); return [...(saved.histories[id] || [])];
      case 'mc_history_clear': get(id); saved.histories[id] = []; persist(); return;
      case 'mc_completions': connect(id); if (!completions[id] || a<boolean>('refresh')) completions[id] = ['help', 'list', 'tps', 'essentials:home', 'luckperms', ...(a<boolean>('refresh') ? ['spark'] : [])]; return [...completions[id]!];
      case 'mc_status': {
        connect(id); const tick = ticks[id] = (ticks[id] || 0) + 1;
        return { online: tick % 2 ? 3 : 2, max: 20, players: tick % 2 ? ['Alex', 'Zibuu', 'Steve'] : ['Alex', 'Zibuu'], tps: [19.95 - (tick % 3) * 0.1, 18.8, 14.8], mspt: '§e5.2 / 8.7 / 21.3 ms' };
      }
      case 'mc_command': {
        const command = a<string>('command').trim().replace(/^\//, ''), [name, ...rest] = command.split(/\s+/), target = get(id);
        if (new TextEncoder().encode(command).length > 1446) fail('rcon_too_long');
        try {
          connect(id); if (!command || /[\r\n\0]/.test(command)) fail('invalid');
          if (!sensitiveCommand(command)) { const history = saved.histories[id] ||= []; history.push(command); saved.histories[id] = history.slice(-500); persist(); }
          audit(target.host_id || 'local', target.name, true, name!, '', 'minecraft');
          switch (name!.toLowerCase()) {
            case 'list': return '§aHay §l3§r§a de un máximo de §l20§r§a jugadores conectados: §fAlex, Zibuu, Steve';
            case 'tps': return '§6TPS de los últimos 1m, 5m, 15m: §a19.95, §e18.80, §c14.80';
            case 'mspt': return '§eMSPT: §f5.2 / 8.7 / 21.3 ms';
            case 'say': return `§d[Servidor] §f${rest.join(' ')}`;
            case 'help': return help(rest[0] || '1');
            case 'version': return '§bPaper §f1.21 · servidor ficticio';
            default: return '§cComando desconocido. Escribe §nhelp§r§c para ver los comandos.';
          }
        } catch (e) { audit(target.host_id || 'local', target.name, false, name || '', (e as { code: string }).code, 'minecraft'); throw e; }
      }
    }
  }
  return { handles: (cmd: string) => ['mc_list', 'mc_save', 'mc_delete', 'mc_command', 'mc_status', 'mc_history', 'mc_history_clear', 'mc_completions'].includes(cmd), call };
}
