import type { ServerStats } from '../bindings';
export function createStatsMock() {
  const connected = new Set<string>(), readings = new Map<string, number>();
  function observe(command: string, args: Record<string, unknown>) {
    if (command === 'vault_lock') connected.clear();
    if (['system_units', 'terminal_open_ssh', 'host_test_connection'].includes(command)) connected.add(String(args.hostId ?? args.id));
  }
  async function read(args: Record<string, unknown>): Promise<ServerStats | null> {
    const host = String(args.hostId), params = new URL(window.location.href).searchParams, mode = params.get('stats');
    if (args.onlyConnected && !connected.has(host)) return null;
    connected.add(host);
    const count = (readings.get(host) ?? 0) + 1; readings.set(host, count);
    if (mode === 'slow') await new Promise(resolve => setTimeout(resolve, 1800));
    if (mode === 'unsupported') throw { code: 'stats_unsupported', detail: 'FreeBSD' };
    if (mode === 'failed' || (mode === 'error' && count === 2)) throw { code: 'stats_failed', detail: 'read.sh: permission denied (mock)' };
    const cpu = (17 + count * 7) % 96, large = mode === 'large', missing = mode === 'missing';
    const data: ServerStats = {
      hostname: host, os: 'Debian GNU/Linux 13 (trixie)', kernel: '6.12.0-amd64', arch: 'x86_64', uptime_secs: 182040 + count * 5, reboot_required: host === 'web-01', cpu_percent: cpu,
      cores_percent: Array.from({ length: large ? 128 : 4 }, (_, i) => (cpu + i * 13) % 100), load: [1.24, 0.88, 0.51],
      memory: { total: 8 * 1024 ** 3, available: (5 - count % 3 / 10) * 1024 ** 3, swap_total: host === 'db-02' ? 0 : 2 * 1024 ** 3, swap_used: 128 * 1024 ** 2 },
      disks: Array.from({ length: large ? 36 : 3 }, (_, i) => ({ mount: i === 0 ? '/' : `/mnt/data-${i}`, device: `/dev/vd${i}`, fs: 'ext4', total: 100 * 1024 ** 3, used: (i === 1 ? 82 : i === 2 ? 50 : 32) * 1024 ** 3, percent: i === 1 ? 82 : i === 2 ? 50 : 32, inodes_percent: i === 2 ? 94 : 21 })),
      network: Array.from({ length: large ? 64 : 2 }, (_, i) => ({ name: i === 0 ? 'eth0' : `br-docker-${i}`, rx: 1024 * (count + i) * 7, tx: 1024 * (count + i) * 3 })),
      top_cpu: Array.from({ length: 10 }, (_, i) => ({ pid: 123 + i, name: i ? `worker-${i}` : 'nginx', user: i ? 'app' : 'www-data', cpu_percent: i ? 14 / i : 124.5, memory: 128 * 1024 ** 2 * (i + 1) })),
      top_memory: Array.from({ length: 10 }, (_, i) => ({ pid: 723 + i, name: i ? `memory-worker-${i}` : 'postgres', user: 'postgres', cpu_percent: 5, memory: 1024 ** 3 / (i + 1) })),
    };
    if (missing) Object.assign(data, { os: null, hostname: '', kernel: '', arch: '', reboot_required: null, cpu_percent: null, cores_percent: [], load: null, memory: null, disks: [], network: [], top_cpu: [], top_memory: [] });
    return data;
  }
  return { observe, read };
}
