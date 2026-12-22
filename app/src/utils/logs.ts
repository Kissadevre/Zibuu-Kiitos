export const LOG_LIMIT = 10_000;
/** Longest line kept (longer lines are cut, with a marker). */
export const LINE_LIMIT = 4096;
const clip = (line: string) => line.length > LINE_LIMIT ? `${line.slice(0, LINE_LIMIT)} …` : line;
/** Keeps incomplete lines between byte chunks; storage is bounded even without newlines. */
export class LogBuffer {
  lines: string[] = [];
  pending = '';
  private decoder = new TextDecoder();
  push(bytes: Uint8Array) { this.append(this.decoder.decode(bytes, { stream: true })); }
  finish() { this.append(this.decoder.decode()); if (this.pending) { this.lines.push(clip(this.pending)); this.pending = ''; } this.trim(); }
  private append(text: string) {
    const parts = (this.pending + text).split('\n');
    this.pending = parts.pop()!.slice(-65536);
    this.lines = [...this.lines, ...parts.slice(-LOG_LIMIT).map(line => clip(line.replace(/\r$/, '')))];
    this.trim();
  }
  private trim() { if (this.lines.length > LOG_LIMIT) this.lines.splice(0, this.lines.length - LOG_LIMIT); }
  snapshot() { return [...this.lines, ...(this.pending ? [this.pending] : [])].slice(-LOG_LIMIT); }
}
export function logLevel(line: string) { return /\b(error|fatal|exception|emerg|crit)\b/i.test(line) ? 'error' : /\b(warn(?:ing)?|alert)\b/i.test(line) ? 'warn' : /\b(info|notice)\b/i.test(line) ? 'info' : 'plain'; }
