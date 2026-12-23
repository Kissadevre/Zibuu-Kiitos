/** Deliberately small, unauthenticated RFB 3.8 fixture. No networking or credentials. */
export class FakeRfbServer {
  private buffer = new Uint8Array();
  private phase = 0;
  private frame = 0;
  private timer?: ReturnType<typeof setTimeout>;
  private closed = false;
  readonly input: { type: string; data: number[] }[] = [];
  constructor(private output: (bytes: ArrayBuffer) => void, private name: string, private seed = 1) {}
  start() { this.send(new TextEncoder().encode('RFB 003.008\n')); }
  private send(bytes: Uint8Array) { if (!this.closed) this.output(bytes.slice().buffer); }
  receive(data: number[]) {
    if (this.closed) return;
    const joined = new Uint8Array(this.buffer.length + data.length); joined.set(this.buffer); joined.set(data, this.buffer.length); this.buffer = joined;
    while (this.buffer.length) {
      let length: number;
      if (this.phase === 0) length = 12;
      else if (this.phase < 3) length = 1;
      else {
        const type = this.buffer[0];
        if (type === 0) length = 20;
        else if (type === 2) { if (this.buffer.length < 4) return; length = 4 + this.u16(2) * 4; }
        else if (type === 3) length = 10;
        else if (type === 4) length = 8;
        else if (type === 5) length = 6;
        else if (type === 6) { if (this.buffer.length < 8) return; length = 8 + new DataView(this.buffer.buffer).getUint32(4); }
        else { this.close(); return; }
      }
      if (this.buffer.length < length) return;
      const packet = this.buffer.slice(0, length); this.buffer = this.buffer.slice(length);
      if (this.phase === 0) { this.phase++; this.send(new Uint8Array([1, 1])); }
      else if (this.phase === 1) { this.phase++; this.send(new Uint8Array(4)); }
      else if (this.phase === 2) { this.phase++; this.init(); }
      else {
        const type = packet[0], names: Record<number, string> = { 0: 'pixelFormat', 2: 'encodings', 3: 'update', 4: 'key', 5: 'pointer', 6: 'clipboard' };
        this.input.push({ type: names[type!]!, data: Array.from(packet) });
        if (this.input.length > 400) this.input.splice(0, 100);
        if (type === 3 && !this.timer) this.timer = setTimeout(() => { this.timer = undefined; this.update(); }, this.frame ? 450 : 0);
      }
    }
  }
  private u16(offset: number) { return this.buffer[offset]! * 256 + this.buffer[offset + 1]!; }
  private init() {
    const name = new TextEncoder().encode(this.name), packet = new Uint8Array(24 + name.length), view = new DataView(packet.buffer);
    view.setUint16(0, 640); view.setUint16(2, 400);
    packet.set([32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0], 4);
    view.setUint32(20, name.length); packet.set(name, 24); this.send(packet);
  }
  private update() {
    const height = this.frame ? 32 : 400, bytes = new Uint8Array(16 + 640 * height * 4), view = new DataView(bytes.buffer);
    view.setUint16(2, 1); view.setUint16(8, 640); view.setUint16(10, height); // Raw rectangle at 0,0
    for (let y = 0; y < height; y++) for (let x = 0; x < 640; x++) {
      const i = 16 + (y * 640 + x) * 4, bar = y < 32, tile = (Math.floor(x / 80) + Math.floor(y / 80)) % 2;
      bytes[i] = bar ? 125 : 55 + tile * 28;
      bytes[i + 1] = bar ? (x < (this.frame * 32) % 640 ? 200 : 90) : 45 + this.seed * 9 + tile * 15;
      bytes[i + 2] = bar ? 60 : 25 + this.seed * 14;
      bytes[i + 3] = 255;
    }
    this.frame++; this.send(bytes);
  }
  clipboard(text: string) {
    // Classic RFB cut text is ISO-8859-1, matching noVNC's non-extended clipboard.
    const textBytes = Uint8Array.from([...text], char => char.codePointAt(0)! <= 255 ? char.codePointAt(0)! : 63), packet = new Uint8Array(8 + textBytes.length);
    packet[0] = 3; new DataView(packet.buffer).setUint32(4, textBytes.length); packet.set(textBytes, 8); this.send(packet);
  }
  close() { this.closed = true; clearTimeout(this.timer); }
}
