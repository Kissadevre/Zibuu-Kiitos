import { EditorState } from '@codemirror/state';
import { indentationFold } from '../src/editor/folding';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { toLf, toFileText, languageFor, validationFor, localValidation, isTextFile } from '../src/utils/editor';
import { retryWithSudo } from '../src/utils/sudo';
import { useSudo } from '../src/stores/sudo';
import { useWorkspace } from '../src/stores/workspace';
import { createEditorMock } from '../src/mock/editor';
import { LogBuffer, logLevel } from '../src/utils/logs';
import { server } from '../src/api';

describe('file format and language selection', () => {
  it('folds indented legacy configuration blocks without hiding the closing delimiter', () => {
    const state = EditorState.create({ doc: 'events {\n  worker_connections 1024;\n}\n' });
    expect(indentationFold(state, 0, 8)).toEqual({ from: 8, to: state.doc.line(2).to });
    expect(indentationFold(state, state.doc.line(2).from, state.doc.line(2).to)).toBeNull();
  });
  it('round-trips CRLF and LF without adding or dropping a final newline', () => {
    for (const text of ['a\r\nb\r\n', 'a\r\nb', '', '\r\n']) expect(toFileText(toLf(text), 'crlf')).toBe(text);
    expect(toFileText('a\nb', 'lf')).toBe('a\nb');
    expect(toFileText('a\r\nb\r\n', 'crlf')).toBe('a\r\nb\r\n');
  });
  it.each([
    ['/etc/nginx/conf.d/site.conf', 'nginx'], ['nginx.conf', 'nginx'], ['a.yaml', 'yaml'], ['a.yml', 'yaml'],
    ['a.json', 'json'], ['a.sh', 'shell'], ['.bashrc', 'shell'], ['a.php', 'php'], ['.env.production', 'properties'],
    ['a.properties', 'properties'], ['a.ini', 'properties'], ['Cargo.toml', 'toml'], ['a.java', 'java'], ['a.kt', 'kotlin'],
    ['a.kts', 'kotlin'], ['a.sql', 'sql'], ['Dockerfile', 'dockerfile'], ['Dockerfile.prod', 'dockerfile'], ['a.xml', 'xml'],
    ['README.md', 'markdown'], [String.raw`C:\app\nginx\site.conf`, 'nginx'], ['unknown', 'text'],
  ])('detects %s as %s', (path, language) => expect(languageFor(path)).toBe(language));
  it('recognizes plain text files for double-click without treating binaries as text', () => {
    for (const path of ['app.log', 'notes.txt', 'sshd_config', 'index.html', 'config.json']) expect(isTextFile(path)).toBe(true);
    for (const path of ['archive.bin', 'app.tar.gz', 'image.png']) expect(isTextFile(path)).toBe(false);
  });
  it('suggests the appropriate remote validator only for matching configurations', () => {
    expect(validationFor('/etc/nginx/nginx.conf')).toBe('nginx'); expect(validationFor('/etc/ssh/sshd_config')).toBe('sshd');
    for (const name of ['compose.yaml', 'compose.yml', 'docker-compose.yml', 'docker-compose.yaml']) expect(validationFor(name)).toBe('compose');
    expect(validationFor('config.json')).toBeUndefined();
  });
  it('validates JSON and YAML locally before uploading', async () => {
    expect(await localValidation('config.json', '{')).toBeTruthy(); expect(await localValidation('config.json', '{"ok":true}')).toBeUndefined();
    expect(await localValidation('compose.yaml', 'a: [')).toBeTruthy(); expect(await localValidation('compose.yaml', 'a: true\n')).toBeUndefined();
  });
});
describe('sudo retry contract', () => {
  it('executes NOPASSWD actions without prompting', async () => {
    const request = vi.fn(); expect(await retryWithSudo(async () => 42, request)).toBe(42); expect(request).not.toHaveBeenCalled();
  });
  it.each(['sudo_password_required', 'sudo_wrong_password'])('prompts on %s then retries exactly once', async code => {
    const action = vi.fn().mockRejectedValueOnce({ code, detail: '' }).mockResolvedValue(42), request = vi.fn();
    expect(await retryWithSudo(action, request)).toBe(42); expect(action).toHaveBeenCalledTimes(2); expect(request).toHaveBeenCalledWith(code === 'sudo_wrong_password');
  });
  it('propagates denied permission, cancellation and a second failure without another retry', async () => {
    const request = vi.fn(); await expect(retryWithSudo(async () => { throw { code: 'sudo_denied', detail: '' }; }, request)).rejects.toMatchObject({ code: 'sudo_denied' }); expect(request).not.toHaveBeenCalled();
    const action = vi.fn().mockRejectedValue({ code: 'sudo_password_required', detail: '' });
    await expect(retryWithSudo(action, async () => { throw { code: 'cancelled' }; })).rejects.toMatchObject({ code: 'cancelled' }); expect(action).toHaveBeenCalledTimes(1);
    await expect(retryWithSudo(action, request)).rejects.toMatchObject({ code: 'sudo_password_required' }); expect(action).toHaveBeenCalledTimes(3);
  });
});
describe('shared sudo dialog state', () => {
  beforeEach(() => setActivePinia(createPinia()));
  afterEach(() => vi.restoreAllMocks());
  it('keeps a wrong password in the dialog, clears it from store state, and retries after validation', async () => {
    const set = vi.spyOn(server, 'sudoSetPassword').mockRejectedValueOnce({ code: 'sudo_wrong_password', detail: '' }).mockResolvedValue();
    const store = useSudo(), action = vi.fn().mockRejectedValueOnce({ code: 'sudo_password_required', detail: '' }).mockResolvedValue('done');
    const pending = store.run('web-01', action); await vi.waitFor(() => expect(store.current?.hostId).toBe('web-01'));
    await store.submit('fictitious', false); expect(store.error).toBe('sudo_wrong_password'); expect(action).toHaveBeenCalledTimes(1);
    await store.submit('fictitious', true); expect(await pending).toBe('done'); expect(store.current).toBeUndefined(); expect(set).toHaveBeenCalledTimes(2); expect(set).toHaveBeenLastCalledWith('web-01', 'fictitious', true);
    expect(JSON.stringify(store.$state)).not.toContain('fictitious');
  });
  it('cancels queued actions on vault lock without retrying them', async () => {
    const store = useSudo(), action = vi.fn().mockRejectedValue({ code: 'sudo_password_required', detail: '' });
    const pending = store.run('web-01', action); const assertion = expect(pending).rejects.toMatchObject({ code: 'cancelled' });
    await vi.waitFor(() => expect(store.current).toBeDefined()); store.reset(); await assertion; expect(action).toHaveBeenCalledTimes(1);
  });
});
describe('log buffering', () => {
  it('decodes split UTF-8 chunks and CRLF, flushes the last incomplete line', () => {
    const buffer = new LogBuffer(), bytes = new TextEncoder().encode('Información\r\núltima');
    for (const byte of bytes) buffer.push(new Uint8Array([byte]));
    expect(buffer.snapshot()).toEqual(['Información', 'última']); buffer.finish(); expect(buffer.lines).toEqual(['Información', 'última']);
  });
  it('retains the latest 10 000 lines and bounds unfinished output', () => {
    const buffer = new LogBuffer(); buffer.push(new TextEncoder().encode(Array.from({ length: 200000 }, (_, i) => `${i}\n`).join('')));
    expect(buffer.lines).toHaveLength(10000); expect(buffer.lines[0]).toBe('190000');
    buffer.push(new TextEncoder().encode('x'.repeat(100000))); expect(buffer.pending.length).toBe(65536); expect(buffer.snapshot()).toHaveLength(10000);
  });
  it('classifies levels without matching words inside other words', () => {
    expect(logLevel('ERROR failed')).toBe('error'); expect(logLevel('warning low space')).toBe('warn'); expect(logLevel('INFO ready')).toBe('info'); expect(logLevel('information')).toBe('plain');
  });
});
describe('editor tabs and fixture contract', () => {
  it('deduplicates paths per endpoint, preserves dirty tabs until confirmed', () => {
    setActivePinia(createPinia()); const s = useWorkspace(); s.go('sftp'); s.openEditor('web-01', '/a.conf'); s.openEditor('web-01', '/a.conf'); expect(s.tabs).toHaveLength(2);
    s.activeTab!.dirty = true; const id = s.activeId; s.closeTab(id); expect(s.pendingCloseId).toBe(id); expect(s.tabs).toHaveLength(2); s.closeTab(id, true); expect(s.tabs).toHaveLength(1);
    s.openEditor('local', '/a.conf'); expect(s.activeTab?.endpointId).toBe('local');
  });
  it('models saved hashes and .bak restoration without storing content in audit', async () => {
    const mock = createEditorMock([]), args = { endpointId: 'local', path: '/config.json' };
    const original = await mock.call('editor_open', args) as { hash: string; content: string };
    const saved = await mock.call('editor_save', { ...args, content: '{"changed":true}', expectedHash: original.hash, backup: true }) as { saved: { hash: string } };
    expect(saved.saved.hash).not.toBe(original.hash);
    const restored = await mock.call('editor_restore_backup', { ...args, expectedHash: saved.saved.hash }) as { content: string }; expect(restored.content).toBe(original.content);
    const audit = await mock.call('audit_list', { filter: { host_id: null, module: null, text: null, ok: null, limit: 100 } }); expect(JSON.stringify(audit)).not.toContain('changed');
    mock.reset();
  });
});

describe("log buffer line limit", () => {
  it("cuts long complete lines", async () => {
    const { LogBuffer, LINE_LIMIT } = await import("../src/utils/logs");
    const b = new LogBuffer();
    b.push(new TextEncoder().encode("x".repeat(LINE_LIMIT * 3) + "\nok\n"));
    const lines = b.snapshot();
    expect(lines[0].length).toBeLessThanOrEqual(LINE_LIMIT + 2);
    expect(lines[1]).toBe("ok");
  });
});

describe("nginx sites without extension", () => {
  it("are nginx and validated as such", () => {
    expect(languageFor("/etc/nginx/sites-available/default")).toBe("nginx");
    expect(validationFor("/etc/nginx/sites-enabled/example.com")).toBe("nginx");
    expect(languageFor("/etc/nginx/mime.types")).not.toBe("nginx");
  });
});
