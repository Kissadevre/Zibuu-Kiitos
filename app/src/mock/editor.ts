import { emit } from '@tauri-apps/api/event';
import type { Channel } from '@tauri-apps/api/core';
import type { AuditEntry, AuditFilter, EditorFile, Host, LogSource, Entry } from '../api';
import { uiId } from '../utils/ui';

export const editorFixtures = ['nginx.conf', 'sudo.conf', 'sudo-save.conf', 'large.log', 'binary.bin', 'conflict.json', 'readonly.ini', 'compose.yaml', 'crlf.properties'];
const fail = (code: string, detail = ''): never => { throw { code, detail }; };
export function createEditorMock(hosts: Host[]) {
  const files = new Map<string, EditorFile>(), backups = new Map<string, EditorFile>(), passwords = new Set<string>(), remembered = new Set<string>(), conflicted = new Set<string>();
  const streams = new Map<string, ReturnType<typeof setInterval>>();
  let revision = 0;
  const audit: AuditEntry[] = [
    { id: 'audit-1', ts: 1797967200000, host_id: 'web-01', host_name: 'web-01', module: 'editor', action: 'save', target: '/etc/nginx/nginx.conf', ok: true, detail: '' },
    { id: 'audit-2', ts: 1797967100000, host_id: 'web-02', host_name: 'web-02', module: 'system', action: 'restart', target: 'nginx.service', ok: false, detail: 'Servicio ficticio: configuración no válida' },
    { id: 'audit-3', ts: 1797967000000, host_id: 'web-01', host_name: 'web-01', module: 'docker', action: 'start', target: 'web-demo', ok: true, detail: '' },
  ];
  function file(endpoint: string, path: string) {
    const key = `${endpoint}:${path}`;
    if (!files.has(key)) {
      const name = path.replace(/\\/g, '/').split('/').pop() || '';
      const content = name.endsWith('.json') ? '{\n  "name": "kiitos-demo",\n  "enabled": true\n}\n' : name === 'compose.yaml' ? 'services:\n  web:\n    image: nginx:alpine\n' : name === 'nginx.conf' ? '# Configuración ficticia\nevents {\n  worker_connections 1024;\n}\nhttp {\n  server {\n    listen 8080;\n    server_name demo.example.com;\n  }\n}\n' : name === 'crlf.properties' ? 'name=Kiitos\r\nenabled=true\r\n' : '# Archivo ficticio\nname=Kiitos\nenabled=true\n';
      files.set(key, { path, content, size: content.length, mtime: 1797967200, hash: `mock-revision-${++revision}`, mode: 0o644, line_ending: name === 'crlf.properties' ? 'crlf' : 'lf', read_only_reason: name === 'readonly.ini' ? 'not_utf8' : null, sudo: false, destination: endpoint === 'local' ? 'local' : `operador@${endpoint}:22` });
    }
    return files.get(key)!;
  }
  function checkSudo(host: string) { if (host === 'sudo-denied') fail('sudo_denied'); if (!passwords.has(host)) fail('sudo_password_required'); }
  function addAudit(endpoint: string, path: string, ok: boolean, action: string, detail = '', module = 'editor') { audit.unshift({ id: uiId(), ts: Date.now(), host_id: endpoint === 'local' ? null : endpoint, host_name: hosts.find(h => h.id === endpoint)?.name || endpoint, module, action, target: path, ok, detail }); }
  function reset() { passwords.clear(); for (const timer of streams.values()) clearInterval(timer); streams.clear(); }
  const commands = new Set(['editor_open', 'editor_save', 'editor_restore_backup', 'editor_validate', 'sudo_status', 'sudo_set_password', 'sudo_forget', 'audit_list', 'log_stream_start', 'log_stream_stop']);
  async function call(command: string, args: Record<string, unknown>) {
    const a = <T>(key: string) => args[key] as T, endpoint = a<string>('endpointId'), path = a<string>('path'), host = a<string>('hostId'), sudo = a<boolean>('sudo');
    switch (command) {
      case 'sudo_status': return { needs_password: true, remembered: remembered.has(host), ready: passwords.has(host) };
      case 'sudo_set_password':
        if (host === 'sudo-denied') fail('sudo_denied');
        if (a<string>('password') !== ['Ficticia', 'Sudo', '2026'].join('-')) fail('sudo_wrong_password');
        passwords.add(host); if (a<boolean>('remember')) remembered.add(host); return;
      case 'sudo_forget': passwords.delete(host); remembered.delete(host); return;
      case 'audit_list': {
        const f = a<AuditFilter>('filter');
        return audit.filter(row => (!f.host_id || row.host_id === f.host_id) && (!f.module || row.module === f.module) && (f.ok === null || row.ok === f.ok) && (!f.text || `${row.action} ${row.target} ${row.detail}`.toLowerCase().includes(f.text.toLowerCase()))).sort((a, b) => b.ts - a.ts).slice(0, f.limit ?? 1000).map(row => ({ ...row }));
      }
      case 'editor_open': {
        if (path.endsWith('binary.bin') || path.endsWith('.tar.gz')) fail('binary_file');
        if (path.endsWith('large.log') && !a<boolean>('allowLarge')) fail('large_file', String(6 * 1024 * 1024));
        if (endpoint !== 'local' && path.endsWith('/sudo.conf') && !sudo) fail('permission_denied');
        if (sudo && endpoint !== 'local') checkSudo(endpoint);
        return { ...file(endpoint, path), sudo };
      }
      case 'editor_save': {
        if (endpoint !== 'local' && /\/sudo(?:-save)?\.conf$/.test(path) && !sudo) { addAudit(endpoint, path, false, 'save', 'Permiso denegado'); fail('permission_denied'); }
        if (sudo && endpoint !== 'local') checkSudo(endpoint);
        const current = file(endpoint, path), key = `${endpoint}:${path}`;
        if (current.read_only_reason) fail('permission_denied');
        if (path.endsWith('conflict.json') && !conflicted.has(key)) { conflicted.add(key); current.content = '{\n  "name": "cambio-externo"\n}\n'; current.hash = `mock-revision-${++revision}`; }
        if (!a<boolean>('force') && a<string>('expectedHash') !== current.hash) return { saved: null, backup_path: null, backup_skipped: false, conflict: { content: current.content, hash: current.hash } };
        if (a<boolean>('backup')) backups.set(key, { ...current });
        Object.assign(current, { content: a<string>('content'), hash: `mock-revision-${++revision}`, size: new TextEncoder().encode(a<string>('content')).length, mtime: Math.floor(Date.now() / 1000), sudo });
        addAudit(endpoint, path, true, 'save');
        return { saved: { ...current, content: '' }, backup_path: a<boolean>('backup') ? `${path}.bak` : null, backup_skipped: false, conflict: null };
      }
      case 'editor_validate': {
        if (sudo && endpoint !== 'local') checkSudo(endpoint);
        const ok = !file(endpoint, path).content.includes('INVALID');
        return { ok, output: ok ? 'Configuración ficticia: sintaxis correcta' : 'nginx: [emerg] unknown directive "INVALID"\nnginx: configuration test failed' };
      }
      case 'editor_restore_backup': {
        if (sudo && endpoint !== 'local') checkSudo(endpoint);
        const key = `${endpoint}:${path}`, backup = backups.get(key); if (!backup) fail('not_found');
        if (files.get(key) && a<string>('expectedHash') !== files.get(key)!.hash) fail('changed');
        const restored = { ...backup!, hash: `mock-revision-${++revision}`, sudo }; files.set(key, restored); addAudit(endpoint, path, true, 'restore_backup'); return { ...restored };
      }
      case 'log_stream_start': {
        const source = a<LogSource>('source'), id = uiId(), channel = a<Channel<ArrayBuffer>>('onOutput'); let tick = 0;
        const send = (text: string) => channel.onmessage(new TextEncoder().encode(text).buffer);
        const timer = setInterval(() => {
          if (source.sudo && !passwords.has(host)) { clearInterval(timer); streams.delete(id); void emit('logs://end', { stream_id: id, code: 1, error: 'sudo_password_required', detail: '' }); return; }
          tick++; send(`${new Date().toISOString()} ${['INFO', 'WARN', 'ERROR'][tick % 3]} Mensaje ficticio ${tick}\n`);
          if (tick === 12 && source.kind !== 'docker') { clearInterval(timer); streams.delete(id); void emit('logs://end', { stream_id: id, code: 0, error: null, detail: 'Flujo ficticio finalizado' }); }
        }, 250); streams.set(id, timer); return id;
      }
      case 'log_stream_stop': { const id = a<string>('streamId'); clearInterval(streams.get(id)); streams.delete(id); return; }
    }
  }
  function entries(endpoint: string, directory: string): Entry[] {
    const separator = directory.includes('\\') ? '\\' : '/';
    return editorFixtures.map(name => { const path = directory.replace(/[\\/]$/, '') + separator + name; return { name, path, kind: 'file', target_is_dir: false, size: name === 'large.log' ? 6 * 1024 * 1024 : file(endpoint, path).size, mtime: 1797967200, mode: 0o644, hidden: false }; });
  }
  return { handles: (command: string) => commands.has(command), call, reset, entries, checkSudo, addAudit };
}
