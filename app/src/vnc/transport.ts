import type { VncChannel } from '../api';
/**
 * noVNC expects WebSocket event ordering. IPC close() can notify synchronously;
 * defer that notification until noVNC has finished installing its close timer.
 */
export class RfbTransport {
  onopen: ((event: Event) => void) | null = null;
  onmessage: ((event: globalThis.MessageEvent) => void) | null = null;
  onclose: ((event: globalThis.CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;
  constructor(private channel: VncChannel) {
    channel.onopen = event => this.onopen?.(event);
    channel.onmessage = event => this.onmessage?.(event);
    channel.onerror = event => this.onerror?.(event);
    channel.onclose = event => { setTimeout(() => this.onclose?.(event), 0); };
  }
  get readyState() { return this.channel.readyState; }
  get protocol() { return this.channel.protocol; }
  get binaryType() { return this.channel.binaryType; }
  set binaryType(value: string) { this.channel.binaryType = value; }
  send(data: ArrayBuffer | Uint8Array) { this.channel.send(data); }
  close() { this.channel.close(); }
}
