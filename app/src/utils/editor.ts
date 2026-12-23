import type { ValidateKind } from '../api';

export function toLf(text: string) { return text.replace(/\r\n/g, '\n'); }
export function toFileText(text: string, ending: string) {
  const lf = toLf(text);
  return ending === 'crlf' ? lf.replace(/\n/g, '\r\n') : lf;
}
export function languageFor(path: string): string {
  const p = path.replace(/\\/g, '/').toLowerCase(), name = p.split('/').pop() || '';
  if (name === 'nginx.conf' || (p.includes('/nginx/') && (name.endsWith('.conf') || /\/nginx\/(sites-available|sites-enabled|conf\.d|snippets)\//.test(p)))) return 'nginx';
  if (/\.ya?ml$/.test(name)) return 'yaml';
  if (/\.json$/.test(name)) return 'json';
  if (/\.(sh|bash|zsh)$/.test(name) || ['.bashrc', '.zshrc', '.profile'].includes(name)) return 'shell';
  if (/\.php$/.test(name)) return 'php';
  if (/\.toml$/.test(name)) return 'toml';
  if (/\.(properties|ini|conf)$/.test(name) || /^\.env(?:\.|$)/.test(name)) return 'properties';
  if (/\.java$/.test(name)) return 'java';
  if (/\.kts?$/.test(name)) return 'kotlin';
  if (/\.sql$/.test(name)) return 'sql';
  if (/^dockerfile(?:\.|$)/.test(name)) return 'dockerfile';
  if (/\.(xml|svg)$/.test(name)) return 'xml';
  if (/\.(md|markdown)$/.test(name)) return 'markdown';
  return 'text';
}
export function validationFor(path: string): ValidateKind | undefined {
  const name = path.replace(/\\/g, '/').split('/').pop()?.toLowerCase();
  if (languageFor(path) === 'nginx') return 'nginx';
  if (name === 'sshd_config') return 'sshd';
  if (/^(docker-)?compose\.ya?ml$/.test(name || '')) return 'compose';
}
export function isTextFile(path: string) {
  const name = path.replace(/\\/g, '/').split('/').pop()?.toLowerCase() || '';
  return languageFor(path) !== 'text' || /\.(txt|log|csv|tsv|cfg|config|html?|css|js|ts|vue|rs|py|rb|c|h|cpp)$/.test(name) || ['sshd_config', 'hosts', 'fstab', 'makefile', 'license'].includes(name);
}
export async function localValidation(path: string, text: string): Promise<string | undefined> {
  try {
    if (languageFor(path) === 'json') JSON.parse(text);
    if (languageFor(path) === 'yaml') {
      const { parseDocument } = await import('yaml');
      const doc = parseDocument(text);
      if (doc.errors.length) return doc.errors.map(e => e.message).join('\n');
    }
  } catch (e) { return e instanceof Error ? e.message : String(e); }
}
