import { describe, expect, it, vi } from 'vitest';
import { mosaicColumns, moveDesktop, specialKeys, vncError } from '../src/utils/vnc';
import { FakeRfbServer } from '../src/mock/rfb';
import { createVncMock } from '../src/mock/vnc';
import type { VncDesktopInput } from '../src/bindings';
describe('VNC layout, ordering and actionable errors', () => {
  it('adapts an automatic grid to desktop and tablet widths, and preserves fixed columns', () => {
    expect(mosaicColumns(9, 0, 1080)).toBe(3); expect(mosaicColumns(9, 0, 650)).toBe(2);
    expect(mosaicColumns(16, 0, 180)).toBe(1); expect(mosaicColumns(16, 8, 650)).toBe(8); expect(mosaicColumns(0, 0, 0)).toBe(1);
  });
  it('reorders without mutating saved data or losing desktops at the boundaries', () => {
    const ids = ['a', 'b', 'c']; expect(moveDesktop(ids, 1, -1)).toEqual(['b', 'a', 'c']); expect(ids).toEqual(['a', 'b', 'c']);
    expect(moveDesktop(ids, 0, -1)).toEqual(ids); expect(moveDesktop(ids, 2, 1)).toEqual(ids); expect(moveDesktop(ids, 0, 1)).toEqual(['b', 'a', 'c']);
  });
  it('maps every transport error and keeps the server refusal detail', () => {
    for (const code of ['vnc_auth', 'vnc_password_required', 'vnc_unsupported_auth', 'vnc_timeout', 'vnc_io', 'vnc_refused', 'vnc_too_many', 'vnc_closed', 'vnc_protocol']) expect(vncError({ code }).key).toBe(`vnc.errors.${code}`);
    expect(vncError({ code: 'vnc_refused', detail: 'Maintenance' }).detail).toBe('Maintenance');
    expect(vncError({ code: 'vnc_auth' }).editable).toBe(true); expect(vncError({ code: 'vnc_io' }).editable).toBe(false); expect(vncError(null).key).toBe('vnc.errors.vnc_protocol');
    expect(specialKeys.filter(k => /^f\d+$/.test(k.id))).toHaveLength(12);
  });
});
describe('fake RFB 3.8 wire server', () => {
  it('handles fragmented handshake and emits the declared pixel format, dimensions and name', () => {
    const output: Uint8Array[] = [], server = new FakeRfbServer(b => output.push(new Uint8Array(b)), 'Fixture'); server.start();
    expect(new TextDecoder().decode(output.shift())).toBe('RFB 003.008\n');
    const version = Array.from(new TextEncoder().encode('RFB 003.008\n')); server.receive(version.slice(0, 4)); expect(output).toHaveLength(0); server.receive(version.slice(4)); expect(Array.from(output.shift()!)).toEqual([1, 1]);
    server.receive([1]); expect(Array.from(output.shift()!)).toEqual([0, 0, 0, 0]); server.receive([1]); const init = output.shift()!, view = new DataView(init.buffer);
    expect(view.getUint16(0)).toBe(640); expect(view.getUint16(2)).toBe(400); expect(init[4]).toBe(32); expect(init[7]).toBe(1); expect(new TextDecoder().decode(init.slice(24))).toBe('Fixture'); server.close();
  });
  it('renders raw colour pixels and records key, pointer and cut text packets', async () => {
    const output: Uint8Array[] = [], server = new FakeRfbServer(b => output.push(new Uint8Array(b)), 'Fixture'); server.start(); server.receive(Array.from(new TextEncoder().encode('RFB 003.008\n'))); server.receive([1, 1]); output.length = 0;
    server.receive([4, 1, 0, 0, 0, 0, 0, 65, 5, 1, 0, 10, 0, 20, 6, 0, 0, 0, 0, 0, 0, 2, 72, 105]);
    expect(server.input.map(p => p.type)).toEqual(['key', 'pointer', 'clipboard']);
    server.receive([3, 0, 0, 0, 0, 0, 2, 128, 1, 144]); await new Promise(resolve => setTimeout(resolve, 5));
    expect(output[0]?.length).toBe(16 + 640 * 400 * 4); expect(Array.from(output[0]!.slice(16, 20))).not.toEqual([0, 0, 0, 0]);
    server.clipboard('Remote ñ'); expect(output.at(-1)?.[0]).toBe(3); expect(Array.from(output.at(-1)!.slice(8))).toEqual([82, 101, 109, 111, 116, 101, 32, 241]); server.close();
  });
});

describe('IPC transport interoperability', () => {
  it('delivers close asynchronously like a WebSocket, after noVNC can register its timer', async () => {
    const { RfbTransport } = await import('../src/vnc/transport');
    const channel = { readyState: 'open', protocol: '', binaryType: 'arraybuffer', send: vi.fn(), onopen: null, onmessage: null, onerror: null, onclose: null as ((event: globalThis.CloseEvent) => void) | null, close() { this.readyState = 'closed'; this.onclose?.(new globalThis.CloseEvent('close')); } };
    const transport = new RfbTransport(channel as unknown as import('../src/api').VncChannel), closed = vi.fn(); transport.onclose = closed;
    transport.send(new Uint8Array([1])); expect(channel.send).toHaveBeenCalledWith(new Uint8Array([1]));
    transport.close(); expect(transport.readyState).toBe('closed'); expect(closed).not.toHaveBeenCalled();
    await new Promise(resolve => setTimeout(resolve, 5)); expect(closed).toHaveBeenCalledOnce();
  });
});


describe('VNC password byte limit', () => {
  it('rejects contraseñ (9 UTF-8 bytes) and accepts secreto1 (8 bytes)', async () => {
    const previous = sessionStorage.getItem('kiitos-mock-vnc');
    sessionStorage.removeItem('kiitos-mock-vnc');
    const mock = createVncMock();
    const input: VncDesktopInput = { name: 'Prueba UTF-8', host_id: null, mode: 'direct', vnc_host: '127.0.0.1', vnc_port: 5900, password: 'contraseñ', quality: 6, compression: 2 };
    try {
      await expect(mock.call('vnc_save', { id: null, input })).rejects.toMatchObject({ code: 'invalid' });
      await expect(mock.call('vnc_save', { id: null, input: { ...input, password: 'secreto1' } })).resolves.toMatchObject({ name: input.name, has_password: true });
    } finally {
      if (previous === null) sessionStorage.removeItem('kiitos-mock-vnc');
      else sessionStorage.setItem('kiitos-mock-vnc', previous);
    }
  });
});
