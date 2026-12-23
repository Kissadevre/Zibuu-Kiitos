import type { DockerContainer, DockerStats } from '../api';

export interface DockerGroup {
  project: string | null;
  containers: DockerContainer[];
  directory: string | null;
  files: string[];
}
export function groupContainers(containers: DockerContainer[], text = '', runningOnly = false): DockerGroup[] {
  const groups = new Map<string | null, DockerContainer[]>();
  for (const container of containers) {
    const key = container.compose_project || null;
    groups.set(key, [...(groups.get(key) || []), container]);
  }
  const words = text.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
  return [...groups].sort(([a], [b]) => a === null ? 1 : b === null ? -1 : a.localeCompare(b)).flatMap(([project, all]) => {
    const visible = all.filter(c => (!runningOnly || c.state === 'running') && words.every(word => [c.name, c.image, c.ports, c.status, c.compose_service, project].some(value => value?.toLocaleLowerCase().includes(word))));
    if (!visible.length) return [];
    // Project actions use metadata from the entire project, even with a filter.
    const metadata = all.find(c => c.compose_dir);
    return [{ project, containers: visible, directory: metadata?.compose_dir || null, files: metadata?.compose_files || [] }];
  });
}
const percent = new Intl.NumberFormat('es', { maximumFractionDigits: 1 });
export function formatPercent(value: number | undefined) {
  return value === undefined || !Number.isFinite(value) ? '—' : `${percent.format(Math.max(0, value))} %`;
}
/** Docker can report >100% CPU across cores; only the visual bar is capped. */
export function barPercent(value: number | undefined) { return Number.isFinite(value) ? Math.min(100, Math.max(0, value!)) : 0; }
export function containerStats(container: DockerContainer, samples: DockerStats[]) {
  if (container.state !== 'running') return undefined;
  return samples.find(s => s.id === container.id || s.name === container.name || container.id.startsWith(s.id));
}
