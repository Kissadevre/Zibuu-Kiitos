export interface MinecraftSpan { text: string; color?: string; bold: boolean; italic: boolean; underline: boolean; strike: boolean }
/** Parse formatting into text spans. Vue escapes the text; server output is never HTML. */
export function parseMinecraft(text: string): MinecraftSpan[] {
  const spans: MinecraftSpan[] = [];
  let style: Omit<MinecraftSpan, 'text'> = { bold: false, italic: false, underline: false, strike: false }, start = 0;
  const flush = (end: number) => { if (end > start) spans.push({ text: text.slice(start, end), ...style }); };
  for (let i = 0; i < text.length - 1; i++) {
    if (text[i] !== '§') continue;
    const code = text[i + 1]!.toLowerCase();
    if (!'0123456789abcdeflonmr'.includes(code)) continue;
    flush(i);
    if ('0123456789abcdefr'.includes(code)) style = { bold: false, italic: false, underline: false, strike: false, color: code === 'r' ? undefined : code };
    else if (code === 'l') style.bold = true;
    else if (code === 'o') style.italic = true;
    else if (code === 'n') style.underline = true;
    else if (code === 'm') style.strike = true;
    i++; start = i + 1;
  }
  flush(text.length); return spans;
}
export const vanillaCommands = 'advancement attribute ban ban-ip banlist bossbar clear clone damage data datapack deop difficulty effect enchant execute experience fill fillbiome forceload function gamemode gamerule give help kick kill list locate loot me msg op pardon pardon-ip particle perf place playsound publish recipe reload return ride save-all save-off save-on say schedule scoreboard seed setblock setidletimeout setworldspawn spawnpoint spectate spreadplayers stop summon tag team teammsg teleport tell tellraw tick time title tp trigger version weather whitelist worldborder xp paper timings tps mspt plugins'.split(' ');
export function mergeCompletions(...lists: string[][]): string[] {
  return [...new Set(lists.flat().map(s => s.trim().replace(/^\//, '').toLowerCase()).filter(s => /^[\w:.-]+$/.test(s)))].sort();
}
export function commandSuggestions(input: string, commands: string[]) {
  const prefix = input.replace(/^\//, '').toLowerCase();
  return prefix && !/\s/.test(prefix) ? commands.filter(c => c.startsWith(prefix)) : [];
}
export class CommandHistory {
  index: number; draft = '';
  constructor(public entries: string[]) { this.index = entries.length; }
  navigate(direction: -1 | 1, current: string) {
    if (this.index === this.entries.length) this.draft = current;
    this.index = Math.max(0, Math.min(this.entries.length, this.index + direction));
    return this.entries[this.index] ?? this.draft;
  }
}
export function sensitiveCommand(command: string) { return /password|pass|token|secret|key|login|register|auth/i.test(command); }
