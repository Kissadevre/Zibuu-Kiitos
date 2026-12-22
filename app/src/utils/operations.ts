import type { CheckResultRow } from '../bindings/CheckResultRow';
import type { ConflictPolicy } from '../bindings/ConflictPolicy';
import type { PromptAnswer } from '../bindings/PromptAnswer';
export const formatBytes = (n: number) => n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(1)} KiB` : n < 1073741824 ? `${(n / 1048576).toFixed(1)} MiB` : `${(n / 1073741824).toFixed(1)} GiB`;
export const formatDate = (ms: number | null | undefined) => ms == null ? '—' : new Intl.DateTimeFormat('es', { dateStyle: 'short', timeStyle: 'short' }).format(ms);
export const percent = (value: number | null | undefined) => value == null ? '—' : `${value.toFixed(1)} %`;
export function modeToRwx(mode: number | null) {
    if (mode == null)
        return '—';
    let text = [8, 7, 6, 5, 4, 3, 2, 1, 0].map((bit, i) => mode & (1 << bit) ? 'rwx'[i % 3] : '-').join('');
    if (mode & 0o4000)
        text = text.slice(0, 2) + (mode & 0o100 ? 's' : 'S') + text.slice(3);
    if (mode & 0o2000)
        text = text.slice(0, 5) + (mode & 0o010 ? 's' : 'S') + text.slice(6);
    if (mode & 0o1000)
        text = text.slice(0, 8) + (mode & 0o001 ? 't' : 'T');
    return text;
}
export function parseOctal(text: string) { return /^[0-7]{3,4}$/.test(text) ? parseInt(text, 8) : null; }
export function conflictAnswer(policy: Exclude<ConflictPolicy, 'ask'>, applyToAll: boolean): PromptAnswer {
    return { kind: 'conflict', decision: { policy, apply_to_all: applyToAll } };
}
/** Time-spaced slots expose missed intervals instead of compressing gaps into successes. */
export function recentSlots(rows: CheckResultRow[], intervalSecs: number, count = 40, now = Date.now()) {
    const step = intervalSecs * 1000;
    const end = Math.max(rows[rows.length - 1]?.ts_ms ?? now, now - step);
    return Array.from({ length: count }, (_, i) => {
        const time = end - (count - 1 - i) * step;
        return [...rows].reverse().find(r => r.ts_ms > time - step * .6 && r.ts_ms <= time + step * .4)?.status ?? 'unknown';
    });
}
export async function cronResult(expr: string, preview: (expr: string) => Promise<number[]>) {
    if (!expr.trim())
        return { times: [] as number[], error: '' };
    try {
        return { times: await preview(expr), error: '' };
    }
    catch (e) {
        if (typeof e === 'object' && e && 'code' in e && e.code === 'invalid_cron')
            return { times: [] as number[], error: 'invalid_cron' };
        throw e;
    }
}
export function defaultCheck(kind: string): Record<string, unknown> {
    const common = { host: 'example.com', degraded_ms: null };
    switch (kind) {
        case 'ping': return { kind, ...common, count: 3 };
        case 'tcp': return { kind, ...common, port: 443 };
        case 'http': return { kind, url: 'https://example.com', method: 'GET', headers: [], body: null, follow_redirects: true, verify_tls: true, accepted_status: '200-399', keyword: null, keyword_absent: false, degraded_ms: null };
        case 'dns': return { kind, name: 'example.com', record_type: 'A', server: null, expected: null };
        case 'tls': return { kind, host: 'example.com', port: 443, sni: null, warn_days: 14 };
        case 'ssh_command': return { kind, host_id: '', command: 'systemctl is-active nginx', expected_exit: 0, expected_output: null };
        case 'udp': return { kind, host: '192.0.2.10', port: 123, payload: '', expected: null };
        case 'snmp': return { kind, host: '192.0.2.10', port: 161, community: '', oid: '1.3.6.1.2.1.1.3.0', expected: null };
        default: return { kind: 'database', engine: 'mysql', url: 'mysql://operador@192.0.2.10:3306/app', password: '', query: null };
    }
}
