import type { Channel } from '@tauri-apps/api/core';
import { emit } from '@tauri-apps/api/event';
import type { VncDesktopView, VncDesktopInput, VncMosaic, VncMosaicInput } from '../bindings';
import { uiId } from '../utils/ui';
import { FakeRfbServer } from './rfb';
export function createVncMock(empty = false) {
  const desktop = (id: string, name: string, mode = 'ssh', has_password = false): VncDesktopView => ({ id, name, mode, host_id: mode === 'ssh' ? 'web-01' : null, has_password, vnc_host: '127.0.0.1', vnc_port: 5900, quality: 6, compression: 2, created_at: Date.now(), updated_at: Date.now() });
  const fixtures = [desktop('studio', 'Estudio · Diseño', 'ssh', true), desktop('office', 'Oficina · VPN', 'direct'), desktop('auth', 'Pruebas · Contraseña incorrecta', 'direct', true), desktop('unsupported', 'Pruebas · Autenticación incompatible', 'direct'), desktop('drops', 'Pruebas · Sesión breve', 'direct'), ...Array.from({ length: 7 }, (_, i) => desktop(`screen-${i + 1}`, `Puesto ${String(i + 1).padStart(2, '0')}`, 'ssh'))];
  const mosaic = (id: string, name: string, desktops: string[]): VncMosaic => ({ id, name, desktops, columns: 0, quality: 2, compression: 9, created_at: Date.now(), updated_at: Date.now() });
  let saved: { desktops: VncDesktopView[]; mosaics: VncMosaic[]; passwords: Record<string, string> };
  try { saved = JSON.parse(sessionStorage.getItem('kiitos-mock-vnc') || 'null'); } catch { saved = null as unknown as typeof saved; }
  saved ||= { desktops: fixtures, mosaics: [mosaic('office', 'Oficina', ['studio', 'office']), mosaic('nine', 'Sala de operaciones', ['studio', 'office', ...Array.from({ length: 7 }, (_, i) => `screen-${i + 1}`)])], passwords: { studio: ['Demo', '26'].join('-') } };
  if (empty) saved = { desktops: [], mosaics: [], passwords: {} };
  const sessions = new Map<string, { desktopId: string; server: FakeRfbServer; timer?: ReturnType<typeof setTimeout> }>();
  const history: { sessionId: string; desktopId: string; openedAt: number; input: FakeRfbServer['input']; closed: boolean }[] = [];
  const screenshots: { name: string; bytes: number[] }[] = [];
  const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value));
  function fail(code: string, detail = ''): never { throw { code, detail }; }
  function get(id: string) { const value = saved.desktops.find(d => d.id === id); if (!value) fail('not_found'); return value; }
  const persist = () => sessionStorage.setItem('kiitos-mock-vnc', JSON.stringify(saved));
  function close(id: string, code: string | null = null, message: string | null = null) {
    const session = sessions.get(id); if (!session) return;
    clearTimeout(session.timer); session.server.close(); sessions.delete(id); history.find(h => h.sessionId === id)!.closed = true;
    void emit('vnc://closed', { session_id: id, code, message });
  }
  function reset() { for (const id of [...sessions.keys()]) close(id); }
  async function call(cmd: string, args: Record<string, unknown>) {
    const a = <T>(key: string) => args[key] as T;
    switch (cmd) {
      case 'vnc_list': return clone(saved.desktops);
      case 'vnc_mosaic_list': return clone(saved.mosaics);
      case 'vnc_save': {
        const input = a<VncDesktopInput>('input'), id = a<string | null>('id');
        if (!input.name.trim() || !input.vnc_host.trim() || !['ssh', 'direct'].includes(input.mode) || (input.mode === 'ssh' && !input.host_id) || !Number.isInteger(input.vnc_port) || input.vnc_port < 1 || input.vnc_port > 65535 || new TextEncoder().encode(input.password || '').length > 8) fail('invalid');
        const target = id ? get(id) : desktop(uiId(), input.name); if (!id) saved.desktops.push(target);
        const { password, ...fields } = input; Object.assign(target, fields, { updated_at: Math.max(Date.now(), target.updated_at + 1) });
        if (password !== null) { target.has_password = !!password; if (password) saved.passwords[target.id] = password; else delete saved.passwords[target.id]; }
        persist(); return clone(target);
      }
      case 'vnc_delete': {
        const id = a<string>('id'); get(id); saved.desktops = saved.desktops.filter(d => d.id !== id); delete saved.passwords[id];
        saved.mosaics.forEach(m => m.desktops = m.desktops.filter(d => d !== id));
        for (const [sessionId, session] of sessions) if (session.desktopId === id) close(sessionId); persist(); return;
      }
      case 'vnc_mosaic_save': {
        const input = a<VncMosaicInput>('input'), id = a<string | null>('id');
        if (!input.name.trim() || !input.desktops.length || input.desktops.length > 16 || new Set(input.desktops).size !== input.desktops.length || input.columns < 0 || input.columns > 8) fail('invalid'); input.desktops.forEach(get);
        const target = id ? saved.mosaics.find(m => m.id === id) : mosaic(uiId(), input.name, []); if (!target) fail('not_found'); if (!id) saved.mosaics.push(target);
        Object.assign(target, clone(input), { updated_at: Math.max(Date.now(), target.updated_at + 1) }); persist(); return clone(target);
      }
      case 'vnc_mosaic_delete': saved.mosaics = saved.mosaics.filter(m => m.id !== a<string>('id')); return persist();
      case 'vnc_open': {
        const d = get(a<string>('desktopId'));
        if (d.id === 'auth' && saved.passwords[d.id] !== ['Demo', '26'].join('-')) fail('vnc_auth');
        if (d.id === 'unsupported' && d.vnc_host === '127.0.0.1') fail('vnc_unsupported_auth');
        const errors: Record<string, string> = { 'timeout.example': 'vnc_timeout', 'offline.example': 'vnc_io', 'password.example': 'vnc_password_required', 'refused.example': 'vnc_refused' };
        if (errors[d.vnc_host]) fail(errors[d.vnc_host]!, d.vnc_host === 'refused.example' ? 'Servidor en mantenimiento' : '');
        if (sessions.size >= 32) fail('vnc_too_many');
        const id = uiId(), channel = a<Channel<ArrayBuffer>>('onData');
        const server = new FakeRfbServer(bytes => setTimeout(() => channel.onmessage(bytes), 0), d.name, (saved.desktops.indexOf(d) % 9) + 1);
        const session: { desktopId: string; server: FakeRfbServer; timer?: ReturnType<typeof setTimeout> } = { desktopId: d.id, server };
        sessions.set(id, session); history.push({ sessionId: id, desktopId: d.id, openedAt: Date.now(), input: server.input, closed: false });
        if (d.id === 'drops') session.timer = setTimeout(() => close(id, 'vnc_io', 'Sesión ficticia finalizada'), 3500);
        server.start(); return id;
      }
      case 'vnc_send': sessions.get(a<string>('sessionId'))?.server.receive(a<number[]>('data')); return;
      case 'vnc_ack': return;
      case 'vnc_close': return close(a<string>('sessionId'));
      case 'vnc_close_all': return reset();
      case 'vnc_save_screenshot': screenshots.push({ name: a<string>('name'), bytes: a<number[]>('png') }); return `/mock/capturas/${a<string>('name')}.png`;
      case 'vnc_mock_state': return clone({ active: sessions.size, history, screenshots });
      case 'vnc_mock_clipboard': for (const session of sessions.values()) if (session.desktopId === a<string>('desktopId')) session.server.clipboard(a<string>('text')); return;
    }
  }
  return { handles: (cmd: string) => cmd.startsWith('vnc_'), call, reset };
}
