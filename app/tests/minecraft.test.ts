import { afterEach, describe, expect, it, vi } from 'vitest';
import { clearMocks } from '@tauri-apps/api/mocks';
import { CommandHistory, commandSuggestions, mergeCompletions, parseMinecraft, sensitiveCommand, vanillaCommands } from '../src/utils/minecraft';
import { installMock } from '../src/mock/backend';
import { minecraft, server } from '../src/api';
afterEach(() => { vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); sessionStorage.removeItem('kiitos-mock-minecraft'); });
describe('Minecraft text and command interaction', () => {
  it('parses all sixteen colours, uppercase codes and resets formatting on colours and reset', () => {
    const colors = '0123456789abcdef';
    const spans = parseMinecraft([...colors].map(c => `§${c}${c}`).join(''));
    expect(spans.map(s => s.color).join('')).toBe(colors); expect(spans.map(s => s.text).join('')).toBe(colors);
    expect(parseMinecraft('§A§l§o§n§mTodas§r normal §Lnegrita§9azul')).toEqual([
      { text: 'Todas', color: 'a', bold: true, italic: true, underline: true, strike: true },
      { text: ' normal ', color: undefined, bold: false, italic: false, underline: false, strike: false },
      { text: 'negrita', color: undefined, bold: true, italic: false, underline: false, strike: false },
      { text: 'azul', color: '9', bold: false, italic: false, underline: false, strike: false },
    ]);
  });
  it('preserves line breaks, literal HTML, unsupported codes and trailing section signs', () => {
    expect(parseMinecraft('§c<script>\n§ztest§').map(s => s.text).join('')).toBe('<script>\n§ztest§');
    expect(parseMinecraft('')).toEqual([]); expect(parseMinecraft('§a§l')).toEqual([]);
  });
  it('navigates oldest-first history with bounds and restores the unfinished draft', () => {
    const history = new CommandHistory(['list', 'tps']);
    expect(history.navigate(-1, 'say borrador')).toBe('tps'); expect(history.navigate(-1, 'tps')).toBe('list'); expect(history.navigate(-1, 'list')).toBe('list');
    expect(history.navigate(1, 'list')).toBe('tps'); expect(history.navigate(1, 'tps')).toBe('say borrador'); expect(history.navigate(1, 'nuevo borrador')).toBe('nuevo borrador');
    expect(new CommandHistory([]).navigate(-1, 'draft')).toBe('draft');
  });
  it('merges cached plugin and vanilla commands safely and completes only the command name', () => {
    const merged = mergeCompletions(vanillaCommands, ['/TPS', 'tps', ' essentials:home ', 'bad command', '<script>', '', 'spark']);
    expect(merged.filter(s => s === 'tps')).toHaveLength(1); expect(merged).toContain('essentials:home'); expect(merged).toContain('spark'); expect(merged).not.toContain('<script>');
    expect(commandSuggestions('/TP', merged)).toEqual(['tp', 'tps']); expect(commandSuggestions('say tp', merged)).toEqual([]); expect(commandSuggestions('', merged)).toEqual([]);
  });
  it('filters credential-like commands without losing normal commands', () => {
    for (const text of ['authme register foo', 'login x', 'APIKEY abc', 'say token=abc', 'password foo', 'pass foo', 'secret foo']) expect(sensitiveCommand(text)).toBe(true);
    expect(sensitiveCommand('/say hola')).toBe(false);
  });
  it('mock accepts 1446 UTF-8 bytes and rejects longer commands before connection or history', async () => {
    vi.useFakeTimers(); window.history.replaceState({}, '', '/?scenario=workspace'); await installMock();
    await minecraft.clearHistory('paper');
    const accepted = ['say ' + 'a'.repeat(1442), 'say ' + 'é'.repeat(721), 'say ' + '🎮'.repeat(360) + 'é'];
    for (const command of accepted) {
      expect(new TextEncoder().encode(command)).toHaveLength(1446);
      await expect(minecraft.command('paper', ` /${command} `)).resolves.toContain('[Servidor]');
      const history = await minecraft.history('paper');
      for (const id of ['paper', 'no-password']) await expect(minecraft.command(id, command + 'a')).rejects.toMatchObject({ code: 'rcon_too_long' });
      expect(await minecraft.history('paper')).toEqual(history);
      expect(await minecraft.history('no-password')).toEqual([]);
    }
    expect(await minecraft.history('paper')).toEqual(accepted);
  });
  it('mock persists CRUD and history, merges refreshed help, audits names only and distinguishes errors', async () => {
    vi.useFakeTimers(); window.history.replaceState({}, '', '/?scenario=workspace'); await installMock();
    const initial = await minecraft.list(); expect(initial).toHaveLength(3); expect(initial[0]?.has_password).toBe(true);
    await expect(minecraft.status('no-password')).rejects.toMatchObject({ code: 'rcon_password_required' }); await expect(minecraft.command('wrong-password', 'list')).rejects.toMatchObject({ code: 'rcon_auth' });
    const input = { name: 'Nuevo', mode: 'ssh', host_id: 'web-01', rcon_host: '127.0.0.1', rcon_port: 25575, server_dir: '/srv/test', log_path: '', log_sudo: true, password: ['Ficticia', 'Rcon', '2026'].join('-') };
    const created = await minecraft.save(null, input); expect(created.log_file).toBe('/srv/test/logs/latest.log');
    await minecraft.save(created.id, { ...input, name: 'Editado', password: null }); expect(await minecraft.command(created.id, '/say hola')).toContain('§d');
    await minecraft.command(created.id, 'authme register privado'); expect(await minecraft.history(created.id)).toEqual(['say hola']);
    expect((await minecraft.completions(created.id, false))).not.toContain('spark'); expect((await minecraft.completions(created.id, true))).toContain('spark');
    expect((await minecraft.status(created.id)).online).toBe(3); expect((await minecraft.status(created.id)).online).toBe(2);
    const audit = await server.auditList({ host_id: 'web-01', module: 'minecraft', ok: true, text: '', limit: 100 }); expect(audit.map(e => e.action)).toEqual(['authme', 'say']); expect(JSON.stringify(audit)).not.toContain('privado');
    await installMock(); expect((await minecraft.list()).find(s => s.id === created.id)?.name).toBe('Editado'); expect(await minecraft.history(created.id)).toEqual(['say hola']);
    await minecraft.clearHistory(created.id); expect(await minecraft.history(created.id)).toEqual([]);
    await minecraft.save(created.id, { ...input, rcon_host: 'timeout.example', password: null }); await expect(minecraft.status(created.id)).rejects.toMatchObject({ code: 'rcon_timeout' });
    await minecraft.save(created.id, { ...input, rcon_host: 'offline.example', password: null }); await expect(minecraft.status(created.id)).rejects.toMatchObject({ code: 'rcon_io' });
    await minecraft.remove(created.id); expect(await minecraft.list()).toHaveLength(3);
  });
});
