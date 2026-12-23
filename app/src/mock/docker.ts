import { emit } from '@tauri-apps/api/event';
import type { Channel } from '@tauri-apps/api/core';
import type { DockerContainer, DockerStats } from '../api';
import { uiId } from '../utils/ui';

const fail = (code: string): never => { throw { code, detail: '' }; };
export function createDockerMock(checkSudo: (host: string) => void, audit: (host: string, target: string, ok: boolean, action: string, detail?: string, module?: string) => void) {
  const byHost = new Map<string, DockerContainer[]>(), streams = new Map<string, { timer: ReturnType<typeof setInterval>; host: string; project: string }>();
  let sample = 0;
  function containers(host: string) {
    if (!byHost.has(host)) byHost.set(host, [
      ['tienda-web-1', 'nginx:alpine', 'running', 'tienda', 'web', '0.0.0.0:8080->80/tcp'],
      ['tienda-api-1', 'demo-api:1.0', 'running', 'tienda', 'api', '3000/tcp'],
      ['tienda-db-1', 'postgres:17', 'exited', 'tienda', 'db', '5432/tcp'],
      ['redis-cache', 'redis:7-alpine', 'running', null, null, '6379/tcp'],
      ['tarea-nocturna', 'alpine:3.21', 'exited', null, null, ''],
      ['worker-pausado', 'demo-worker:1.0', 'paused', null, null, ''],
    ].map(([name, image, state, project, service, ports], i) => ({ id: `${host}-container-${i}`, name: name!, image: image!, state: state!, status: state === 'running' ? 'Up 3 hours (healthy)' : state === 'paused' ? 'Up 2 hours (Paused)' : 'Exited (0) 1 hour ago', ports: ports!, created: '2026-12-20 10:00:00', compose_project: project!, compose_service: service!, compose_dir: project ? '/srv/tienda' : null, compose_files: project ? ['/srv/tienda/compose.yaml', '/srv/tienda/compose.prod.yaml'] : [] })));
    return byHost.get(host)!;
  }
  function check(host: string, sudo: boolean) {
    if (host === 'db-02') fail('docker_missing');
    if (host === 'web-02') { if (!sudo) fail('docker_denied'); checkSudo(host); }
    else if (sudo) checkSudo(host);
  }
  function reset() { for (const stream of streams.values()) clearInterval(stream.timer); streams.clear(); }
  function setState(rows: DockerContainer[], action: string) {
    for (const row of rows) { row.state = action === 'stop' ? 'exited' : 'running'; row.status = row.state === 'running' ? 'Up a few seconds (healthy)' : 'Exited (0) just now'; }
  }
  const commands = new Set(['docker_overview', 'docker_stats', 'docker_container_action', 'docker_project_action', 'docker_compose_update']);
  async function call(command: string, args: Record<string, unknown>) {
    const a = <T>(key: string) => args[key] as T, host = a<string>('hostId'), sudo = a<boolean>('sudo');
    if (command === 'log_stream_stop') {
      const id = a<string>('streamId'), stream = streams.get(id)!; clearInterval(stream.timer); streams.delete(id);
      audit(stream.host, stream.project, false, 'compose_update', 'cancelled by the user', 'docker'); return;
    }
    if (command === 'docker_overview') {
      if (host === 'db-02') return { available: false, needs_sudo: false, containers: [] };
      if (host === 'web-02' && !sudo) return { available: true, needs_sudo: true, containers: [] };
    }
    check(host, sudo);
    switch (command) {
      case 'docker_overview': return { available: true, needs_sudo: false, containers: containers(host).map(c => ({ ...c })) };
      case 'docker_stats': {
        sample++;
        return containers(host).filter(c => c.state === 'running').map((c, i) => ({ id: c.id, name: c.name, cpu_percent: Math.round((12 + Math.sin(sample + i) * 8 + i * 3) * 10) / 10, mem_percent: 10 + ((sample + i) % 14), mem_usage: `${100 + (sample + i) % 30}MiB / 2GiB`, net_io: '12MB / 4MB', block_io: '8MB / 1MB' } satisfies DockerStats));
      }
      case 'docker_container_action':
      case 'docker_project_action': {
        const project = command === 'docker_project_action', target = a<string>(project ? 'project' : 'container');
        const rows = containers(host).filter(c => project ? c.compose_project === target : c.name === target);
        if (!rows.length) fail('not_found');
        setState(rows, a('action')); audit(host, target, true, project ? `compose_${a<string>('action')}` : a('action'), '', 'docker'); return;
      }
      case 'docker_compose_update': {
        const id = uiId(), channel = a<Channel<ArrayBuffer>>('onOutput'), project = a<string>('project'); let tick = 0;
        const lines = ['Descargando imágenes…', 'web Pulled', 'api Pulled', 'db Pulled', 'Recreando servicios…', 'Container tienda-web-1 Started', 'Container tienda-api-1 Started', 'Container tienda-db-1 Started', 'Actualización finalizada'];
        const timer = setInterval(() => {
          channel.onmessage(new TextEncoder().encode(lines[tick++] + '\n').buffer);
          if (tick >= lines.length) {
            clearInterval(timer); streams.delete(id); setState(containers(host).filter(c => c.compose_project === project), 'start');
            audit(host, project, true, 'compose_update', '', 'docker');
            void emit('logs://end', { stream_id: id, code: 0, error: null, detail: null });
          }
        }, 500); streams.set(id, { timer, host, project }); return id;
      }
    }
  }
  return { handles: (cmd: string, args: Record<string, unknown>) => commands.has(cmd) || (cmd === 'log_stream_stop' && streams.has(args.streamId as string)), call, check, reset };
}
