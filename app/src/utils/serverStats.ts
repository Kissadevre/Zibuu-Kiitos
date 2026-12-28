import type { ServerStats } from '../bindings';
export const HISTORY_MS = 10 * 60 * 1000;
export type StatsPoint = { at: number; cpu: number | null; memory: number | null; network: number | null; gap: boolean };
export const finite = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value);
export const memoryUsed = (s: ServerStats) => s.memory && finite(s.memory.total) && finite(s.memory.available) ? Math.max(0, s.memory.total - s.memory.available) : null;
export const memoryPercent = (s: ServerStats) => s.memory && finite(s.memory.total) && s.memory.total > 0 && memoryUsed(s) !== null ? memoryUsed(s)! / s.memory.total * 100 : null;
export function networkTotal(s: ServerStats) {
  return s.network.length && s.network.every(n => finite(n.rx) && finite(n.tx)) ? s.network.reduce((sum, n) => sum + n.rx + n.tx, 0) : null;
}
export function samplePoint(s: ServerStats, at: number, gap: boolean): StatsPoint {
  return { at, cpu: finite(s.cpu_percent) ? s.cpu_percent : null, memory: memoryPercent(s), network: networkTotal(s), gap };
}
export function historyPoints(samples: StatsPoint[], field: 'cpu' | 'memory' | 'network', now: number): [number, number | null][] {
  return samples.filter(p => p.at >= now - HISTORY_MS).flatMap(p => p.gap ? [[p.at - 1, null], [p.at, p[field]]] as [number, number | null][] : [[p.at, p[field]]]);
}
export function diskSeverity(percent: unknown, inodes: unknown) {
  const max = Math.max(finite(percent) ? percent : -1, finite(inodes) ? inodes : -1);
  return max >= 90 ? 'danger' : max >= 80 ? 'warning' : '';
}
