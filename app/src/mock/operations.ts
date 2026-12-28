import { emit } from '@tauri-apps/api/event';
import { uiId } from '../utils/ui';
import { joinEndpointPath as joinPath, parentEndpointPath as parentPath, endpointBasename as basename } from '../utils/paths';
import { defaultCheck } from '../utils/operations';
import type { Host, Group, PromptAnswer, Entry, Bookmark, TransferEvent, TransferLog, MonitorSummary, MonitorInput, MonitorDetail, NotificationChannel, ChannelInput, ZabbixServer, ZabbixServerInput, ServerProblems, ZHost, ZabbixLink, Automation, AutomationInput, AutomationRun, RunHost, Targets, Step, Snippet, SnippetInput, CheckConfig, ZProblemUpdate, ZUpdateResult } from '../bindings';
const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value));
const error = (code: string, detail = ''): never => { throw { code, detail }; };
export function createOperationsMock(context: {
    empty?: boolean;
    hosts: Host[];
    groups: Group[];
    unlocked: () => boolean;
    enabled?: (module: string) => boolean;
    prompt: (event: string, data: object) => Promise<PromptAnswer>;
}) {
    const localStyle = new URL(window.location.href).searchParams.get('localPaths');
    const localOs = ['windows', 'unc'].includes(localStyle || '') ? 'windows' : 'linux';
    const joinEndpointPath = (endpoint: string, directory: string, child: string) => joinPath(endpoint, directory, child, localOs);
    const parentEndpointPath = (endpoint: string, path: string) => parentPath(endpoint, path, localOs);
    const endpointBasename = (endpoint: string, path: string) => basename(endpoint, path, localOs);
    const localHome = localStyle === 'windows' ? String.raw`C:\Users\operador\proyecto` : localStyle === 'unc' ? String.raw`\\files.example.com\share\proyecto` : '/home/operador/proyecto';
    const now = Date.now(), folders = new Map<string, Entry[]>(), transfers = new Map<string, TransferEvent>(), logs: TransferLog[] = [], bookmarks: Bookmark[] = [{ id: 'local-work', host_id: null, name: 'Proyecto', path: localHome }, { id: 'web-app', host_id: 'web-01', name: 'Aplicación', path: '/var/www/app' }];
    const monitors: MonitorSummary[] = Array.from({ length: 7 }, (_, i) => {
        const kind = ['http', 'ping', 'dns', 'tls', 'tcp', 'ssh_command', 'snmp'][i], status = ['up', 'up', 'up', 'degraded', 'down', 'paused', 'pending'][i];
        const config = { ...defaultCheck(kind) };
        if (kind === 'ssh_command')
            config.host_id = 'web-01';
        const recent = Array.from({ length: 40 }, (_, n) => ({ ts_ms: now - (39 - n) * 60000, status: i === 4 && n > 29 ? 'down' : i === 3 && n > 35 ? 'degraded' : 'up', latency_ms: i === 4 && n > 29 ? null : Math.round(35 + Math.sin(n) * 8 + i * 3), message: 'Comprobación ficticia' })).filter((_, n) => !(n >= 16 && n <= 21));
        const uptime = { uptime: i === 4 ? 97.8 : i === 3 ? 99.1 : 99.9, coverage: 92 };
        return { monitor: { id: `monitor-${i}`, name: ['Web principal', 'Puerta de enlace', 'DNS interno', 'Certificado web', 'Base de datos', 'Servicio web', 'Router de pruebas'][i], kind, host_id: i === 0 ? 'web-01' : null, group_name: i < 5 ? 'Producción' : 'Pruebas', target: kind === 'http' ? 'https://api.example.com' : kind === 'dns' ? 'example.com' : `10.0.1.${10 + i}`, config, has_secret: kind === 'snmp', interval_secs: 60, timeout_secs: 10, retries: 2, retry_interval_secs: 5, enabled: i !== 5, paused_until: null, reminder_minutes: 30, channel_ids: ['native'] }, status, last: { ...recent[recent.length - 1], status }, recent, uptime_24h: { ...uptime }, uptime_7d: { uptime: i === 4 ? 99.1 : 99.8, coverage: 88 }, uptime_30d: { uptime: i === 4 ? 99.3 : 99.7, coverage: 74 } };
    });
    const channels: NotificationChannel[] = [{ id: 'native', name: 'Este equipo', kind: 'native', config: { chat_id: '', template: null }, has_secret: false, enabled: true }, { id: 'telegram-demo', name: 'Equipo de operaciones', kind: 'telegram', config: { chat_id: '-100000001', template: null }, has_secret: true, enabled: true }];
    const servers: ZabbixServer[] = [{ id: 'zabbix-a', name: 'Zabbix A', url: 'https://zabbix-a.example.com', verify_tls: true, poll_interval_secs: 30, min_severity_notify: 3, api_version: '7.0.22', has_token: true }, { id: 'zabbix-b', name: 'Zabbix B', url: 'https://zabbix-b.example.com', verify_tls: true, poll_interval_secs: 30, min_severity_notify: 4, api_version: '7.4.1', has_token: true }];
    const problems: ServerProblems[] = servers.map((server, serverIndex) => ({ server_id: server.id, server_name: server.name, ok: true, error: null, fetched_at: now, problems: Array.from({ length: 3 }, (_, i) => { const severity = serverIndex === 0 ? [4, 2, 0][i] : [5, 3, 1][i]; return { eventid: `${serverIndex}${i}`, objectid: `trigger-${serverIndex}${i}`, name: ['CPU elevada', 'Carga elevada', 'Agente reiniciado', 'Servicio sin respuesta', 'Poco espacio en disco', 'Nueva versión del agente'][serverIndex * 3 + i], severity, clock: Math.floor(now / 1000) - (i + 1) * 720, acknowledged: false, can_close: i !== 1, suppressed: false, opdata: i === 0 ? 'Último valor: 78 %' : '', hosts: [{ hostid: i === 0 ? '101' : '102', host: i === 0 ? 'web-01' : 'web-02', name: i === 0 ? 'web-01' : 'web-02' }] }; }) }));
    const zHosts: ZHost[] = [{ hostid: '101', host: 'web-01', name: 'web-01', status: 0, groups: ['Producción', 'Web'], addresses: ['10.0.1.10', 'web-01.example.com'] }, { hostid: '102', host: 'web-02', name: 'web-02', status: 0, groups: ['Producción', 'Web'], addresses: ['10.0.1.11', 'web-02.example.com'] }];
    if (context.empty) for (const rows of [monitors, servers, problems, zHosts]) rows.length = 0;
    const links: ZabbixLink[] = [{ host_id: 'web-01', zabbix_server_id: 'zabbix-a', zabbix_hostid: '101', match_kind: 'auto' }];
    const automations: Automation[] = [{ id: 'deploy-web', name: 'Desplegar web', description: 'Comprueba los servicios y prepara el despliegue web.', targets: { host_ids: ['web-01', 'web-02'], group_ids: [], tags: [] }, variables: [{ name: 'servicio', default: 'nginx', prompt: true }], steps: [{ kind: 'run', config: { command: 'systemctl is-active {{servicio}}' } }, { kind: 'upload', config: { local_path: '/home/operador/proyecto/app.tar.gz', remote_path: '/tmp/app.tar.gz' } }, { kind: 'condition', config: { on: 'exit_code', equals: '0', contains: '', else: 'stop' } }], schedule: '0 2 * * *', missed_run_policy: 'skip', concurrency: 2, stop_on_error: true, notify: 'errors', enabled: true, last_scheduled_at: now - 86400000 }, { id: 'check-services', name: 'Revisar servicios', description: 'Verifica el estado de los servicios de pruebas.', targets: { host_ids: [], group_ids: ['test'], tags: [] }, variables: [], steps: [{ kind: 'run', config: { command: 'uptime' } }], schedule: null, missed_run_policy: 'skip', concurrency: 1, stop_on_error: false, notify: 'always', enabled: true, last_scheduled_at: null }];
    const snippets: Snippet[] = [{ id: 'service-status', name: 'Estado de servicio', script: 'systemctl status {{servicio}}', shell: 'bash', variables: [{ name: 'servicio', default: 'nginx', prompt: true }], tags: ['servicios'] }, { id: 'disk-usage', name: 'Uso de disco', script: 'df -h', shell: 'bash', variables: [], tags: ['diagnóstico'] }];
    const runs: AutomationRun[] = [{ id: 'missed-run', automation_id: 'deploy-web', trigger_kind: 'scheduled', status: 'missed', started_at: now - 86400000, finished_at: now - 86400000 }, { id: 'previous-run', automation_id: 'deploy-web', trigger_kind: 'manual', status: 'ok', started_at: now - 172800000, finished_at: now - 172797000 }];
    const runHosts = new Map<string, RunHost[]>();
    runHosts.set('previous-run', context.hosts.filter(h => ['web-01', 'web-02'].includes(h.id)).map(h => ({ run_id: 'previous-run', host_id: h.id, host_name: h.name, status: 'ok', exit_code: 0, output: '[1/3] nginx activo\n[2/3] app.tar.gz transferido\n[3/3] condición satisfecha\n', started_at: now - 172800000, finished_at: now - 172797000 })));
    const timers = new Map<string, ReturnType<typeof setInterval>>();
    function list(endpoint: string, path: string) { const key = `${endpoint}:${path}`; let files = folders.get(key); if (!files) {
        const names = endpoint === 'local' ? ['assets', 'public', 'app.tar.gz', 'config.json', 'README.md', '.env'] : ['assets', 'public', 'index.html', 'app.log', 'config.json', '.profile'];
        files = names.map((name, i) => ({ name, path: joinEndpointPath(endpoint, path, name), kind: i < 2 ? 'dir' : 'file', target_is_dir: false, size: i < 2 ? 0 : name === 'app.tar.gz' ? 50331648 : i === 2 ? 24576 : 2048 + i * 256, mtime: Math.floor(now / 1000) - (endpoint === 'local' ? 60 : 3600), mode: i < 2 ? 0o755 : 0o644, hidden: name.startsWith('.') }));
        folders.set(key, files);
    } return files; }
    function resolveTargets(targets: Targets) { const groups = new Set(targets.group_ids); for (let i = 0; i < context.groups.length; i++)
        for (const group of context.groups)
            if (group.parent_id && groups.has(group.parent_id))
                groups.add(group.id); return context.hosts.filter(h => targets.host_ids.includes(h.id) || (h.group_id && groups.has(h.group_id)) || targets.tags.some(tag => h.tags.includes(tag))); }
    function render(script: string, variables: Record<string, string>) { return script.replace(/\{\{\s*([\w]+)\s*\}\}/g, (_, name: string) => variables[name] ?? error('invalid', `Falta la variable ${name}`)); }
    function cron(expr: string) { const fields = expr.trim().split(/\s+/); if (fields.length !== 5 || fields.some((field, i) => { if (field === '*')
        return false; if (/^\*\/\d+$/.test(field))
        return Number(field.slice(2)) < 1; if (/^\d+$/.test(field))
        return Number(field) > [59, 23, 31, 12, 6][i]; return true; }))
        error('invalid_cron'); return [1, 2, 3].map(day => now + day * 86400000); }
    function save<T extends {
        id: string;
    }>(items: T[], id: string | null, value: Omit<T, 'id'>): T { const result = { ...value, id: id || uiId() } as T; const i = items.findIndex(item => item.id === id); if (i < 0)
        items.push(result);
    else
        items[i] = result; return copy(result); }
    function remove<T extends {
        id: string;
    }>(items: T[], id: string) { const i = items.findIndex(item => item.id === id); if (i < 0)
        error('not_found'); items.splice(i, 1); }
    function monitor(id: string) { return monitors.find(m => m.monitor.id === id) ?? error('not_found'); }
    async function transferEvent(job: TransferEvent) { await emit('sftp://transfer', copy(job)); }
    async function finishTransfer(job: TransferEvent) { clearInterval(timers.get(job.id)); timers.delete(job.id); const log = logs.find(log => log.id === job.id); if (log)
        Object.assign(log, { status: job.state, bytes: job.bytes_done, finished_at: Date.now() }); await transferEvent(job); }
    function progress(job: TransferEvent) { job.state = 'running'; void transferEvent(job); timers.set(job.id, setInterval(() => { if (job.state !== 'running')
        return; job.bytes_done = Math.min(job.bytes_total, job.bytes_done + Math.max(1024, Math.round(job.bytes_total / 16))); job.speed_bps = Math.round(job.bytes_total / 8); if (job.bytes_done >= job.bytes_total) {
        job.state = 'done';
        job.files_done = 1;
        const separator=job.destination.indexOf(':');
        const endpoint=job.destination.slice(0,separator),path=job.destination.slice(separator+1);
        const parent=parentEndpointPath(endpoint,path);
        const files=list(endpoint,parent),name=endpointBasename(endpoint,path);
        const value:Entry={name,path,kind:'file',target_is_dir:false,size:job.bytes_total,mtime:Math.floor(Date.now()/1000),mode:0o644,hidden:name.startsWith('.')};
        const existing=files.findIndex(file=>file.name===name);
        if(existing>=0)files[existing]=value;else files.push(value);
        void finishTransfer(job);
    }
    else
        void transferEvent(job); }, 500)); }
    let tick = 0;
    setInterval(() => {
        if (!context.unlocked()) return;
        tick++;
        const m = monitors[0];
        if (m && context.enabled?.('monitoring') !== false) {
            const result = { monitor_id: m.monitor.id, ts_ms: Date.now(), status: tick % 8 === 0 ? 'pending' : 'up', latency_ms: tick % 8 === 0 ? null : 42 + (tick % 5), message: tick % 8 === 0 ? 'Esperando reintento' : 'HTTP 200' };
            m.status = result.status;
            m.last = { ...result };
            m.recent = [...m.recent.slice(-39), m.last];
            void emit('monitor://result', result);
        }
        for (const p of context.enabled?.('zabbix') === false ? [] : problems) {
            p.fetched_at = Date.now();
            void emit('zabbix://problems', copy(p));
        }
    }, 12000);
    const commands = new Set(['sftp_home', 'sftp_list', 'sftp_stat', 'sftp_mkdir', 'sftp_rename', 'sftp_remove', 'sftp_chmod', 'sftp_transfer', 'sftp_pause', 'sftp_pause_all', 'sftp_cancel', 'sftp_active', 'sftp_close', 'sftp_history', 'bookmarks_list', 'bookmark_add', 'bookmark_delete', 'monitors_list', 'monitor_detail', 'monitor_save', 'monitor_delete', 'monitor_set_enabled', 'monitor_maintenance', 'monitor_check_now', 'monitor_test', 'monitor_events', 'channels_list', 'channel_save', 'channel_delete', 'channel_test', 'zabbix_servers_list', 'zabbix_server_save', 'zabbix_server_delete', 'zabbix_problems', 'zabbix_host_problems', 'zabbix_update_problems', 'zabbix_hosts', 'zabbix_items', 'zabbix_series', 'zabbix_links_list', 'zabbix_link_set', 'zabbix_auto_link', 'automations_list', 'automation_save', 'automation_delete', 'cron_preview', 'automation_preview', 'automation_run', 'automation_cancel', 'automation_runs', 'automation_run_hosts', 'snippets_list', 'snippet_save', 'snippet_delete', 'snippet_render', 'update_check', 'update_install', 'key_forget_file']);
    async function call(cmd: string, args: Record<string, unknown>) {
        const a = <T>(key: string) => args[key] as T, id = a<string>('id');
        switch (cmd) {
            case 'key_forget_file': return;
            case 'sftp_home': return a<string>('endpointId') === 'local' ? localHome : '/var/www/app';
            case 'sftp_list': return copy(list(a('endpointId'), a('path')));
            case 'sftp_stat': {
                const path = a<string>('path');
                return copy(list(a('endpointId'), parentEndpointPath(a('endpointId'),path)).find(e => e.path === path) || null);
            }
            case 'sftp_mkdir': {
                const path = a<string>('path');
                list(a('endpointId'), parentEndpointPath(a('endpointId'),path)).push({ name: endpointBasename(a('endpointId'),path), path, kind: 'dir', target_is_dir: false, size: 0, mtime: Math.floor(Date.now() / 1000), mode: 0o755, hidden: false });
                folders.set(`${a('endpointId')}:${path}`, []);
                return;
            }
            case 'sftp_rename': {
                const from = a<string>('from'), to = a<string>('to'), parent = parentEndpointPath(a('endpointId'),from), entry = list(a('endpointId'), parent).find(e => e.path === from);
                if (!entry)
                    return error('not_found');
                Object.assign(entry, { name: endpointBasename(a('endpointId'),to), path: to });
                return;
            }
            case 'sftp_remove': {
                const paths = a<string[]>('paths');
                for (const files of folders.values())
                    for (let i = files.length - 1; i >= 0; i--)
                        if (paths.includes(files[i].path))
                            files.splice(i, 1);
                return;
            }
            case 'sftp_chmod': {
                const path = a<string>('path'), entry = list(a('endpointId'), parentEndpointPath(a('endpointId'),path)).find(e => e.path === path);
                if (entry)
                    entry.mode = a<number>('mode');
                return;
            }
            case 'sftp_transfer': {
                const ids: string[] = [];
                for (const path of a<string[]>('sourcePaths')) {
                    const sourceId = a<string>('sourceId'), destId = a<string>('destId'), destDir = a<string>('destDir'), name = endpointBasename(sourceId,path), entry = list(sourceId,parentEndpointPath(sourceId,path)).find(e => e.path === path), destination = joinEndpointPath(destId,destDir,name);
                    const job: TransferEvent = { id: uiId(), name, source: `${sourceId}:${path}`, destination: `${destId}:${destination}`, bytes_done: 0, bytes_total: entry?.size || 8388608, files_done: 0, files_total: 1, files_skipped: 0, speed_bps: 0, state: 'queued', error: null };
                    transfers.set(job.id, job);
                    ids.push(job.id);
                    logs.unshift({ id: job.id, source: job.source, destination: job.destination, bytes: 0, status: 'queued', error: null, started_at: Date.now(), finished_at: null });
                    await transferEvent(job);
                    setTimeout(async () => { let policy = a<string>('policy'); const exists = list(destId, destDir).find(e => e.name === name); if (exists && policy === 'ask') {
                        const answer = await context.prompt('sftp://conflict', { info: { transfer_id: job.id, path: destination, source_size: job.bytes_total, source_mtime: entry?.mtime ?? null, dest_size: exists.size, dest_mtime: exists.mtime } });
                        policy = answer.kind === 'conflict' ? answer.decision.policy : 'skip';
                    } if (job.state === 'cancelled')
                        return; if (policy === 'skip') {
                        job.state = 'done';
                        job.files_skipped = 1;
                        await finishTransfer(job);
                        return;
                    } if (policy === 'rename')
                        job.destination += '.copy'; if (policy === 'resume')
                        job.bytes_done = Math.floor(job.bytes_total * .4); progress(job); }, 50);
                }
                return ids;
            }
            case 'sftp_pause': {
                const job = transfers.get(a('transferId'));
                if (job && ['running', 'paused'].includes(job.state)) {
                    job.state = a<boolean>('paused') ? 'paused' : 'running';
                    await transferEvent(job);
                }
                return;
            }
            case 'sftp_pause_all':
                for (const job of transfers.values())
                    if (['running', 'paused'].includes(job.state)) {
                        job.state = a<boolean>('paused') ? 'paused' : 'running';
                        await transferEvent(job);
                    }
                return;
            case 'sftp_cancel': {
                const job = transfers.get(a('transferId'));
                if (job) {
                    job.state = 'cancelled';
                    await finishTransfer(job);
                }
                return;
            }
            case 'sftp_active': return [...transfers.values()].filter(j => ['running', 'paused', 'queued'].includes(j.state)).length;
            case 'sftp_close': return;
            case 'sftp_history': return copy(logs);
            case 'bookmarks_list': return copy(bookmarks.filter(b => (b.host_id || 'local') === a('endpointId')));
            case 'bookmark_add': return save(bookmarks, null, { host_id: a('endpointId') === 'local' ? null : a('endpointId'), path: a('path'), name: a('name') });
            case 'bookmark_delete': return remove(bookmarks, id);
            case 'monitors_list': return copy(monitors);
            case 'monitor_detail': {
                const m = monitor(id), days = a<number>('days'), end = Date.now(), start = end - days * 86400000, gapStart = start + (end - start) * .43, gapEnd = start + (end - start) * .54;
                const results = Array.from({ length: 160 }, (_, i) => ({ ts_ms: start + i * (end - start) / 159, status: 'up', latency_ms: Math.round(40 + Math.sin(i * .37) * 6 + Math.cos(i * .83) * 3), message: 'HTTP 200' })).filter(r => r.ts_ms < gapStart || r.ts_ms > gapEnd);
                return copy({ summary: m, results: days <= 30 ? results : [], rollups: days > 30 ? results.map(r => ({ hour_ts_ms: r.ts_ms, up_count: 60, down_count: 0, degraded_count: 0, latency_avg: r.latency_ms, latency_max: r.latency_ms + 10 })) : [], events: [{ monitor_id: id, ts_ms: now - 7200000, from_status: 'down', to_status: 'up', message: 'Servicio recuperado después de 2 reintentos', notified: true }, { monitor_id: id, ts_ms: now - 7300000, from_status: 'up', to_status: 'down', message: 'Tiempo de espera agotado', notified: true }], observed: [[start, gapStart], [gapEnd, end]] } satisfies MonitorDetail);
            }
            case 'monitor_save': {
                const input = copy(a<MonitorInput>('input')), config = input.config as CheckConfig;
                const secret = !!input.secret || (config.kind === 'snmp' && !!config.community) || (config.kind === 'database' && !!config.password) || (config.kind === 'http' && !!config.headers.length);
                if (config.kind === 'snmp')
                    config.community = '';
                if (config.kind === 'database')
                    config.password = '';
                if (config.kind === 'http')
                    config.headers = [];
                const previous = id ? monitor(id) : null;
                const value = { ...input, id: id || uiId(), kind: config.kind, target: 'host' in config ? config.host : 'url' in config ? config.url : 'name' in config ? config.name : config.host_id, config, has_secret: input.clear_secret ? false : secret || !!previous?.monitor.has_secret, paused_until: null };
                const summary: MonitorSummary = { monitor: value, status: value.enabled ? 'pending' : 'paused', last: previous?.last || null, recent: previous?.recent || [], uptime_24h: previous?.uptime_24h || { uptime: null, coverage: 0 }, uptime_7d: previous?.uptime_7d || { uptime: null, coverage: 0 }, uptime_30d: previous?.uptime_30d || { uptime: null, coverage: 0 } };
                if (previous)
                    Object.assign(previous, summary);
                else
                    monitors.push(summary);
                return copy(value);
            }
            case 'monitor_delete': {
                const i = monitors.findIndex(m => m.monitor.id === id);
                if (i >= 0)
                    monitors.splice(i, 1);
                return;
            }
            case 'monitor_set_enabled': {
                const m = monitor(id);
                m.monitor.enabled = a('enabled');
                m.status = a('enabled') ? 'up' : 'paused';
                return;
            }
            case 'monitor_maintenance':
                monitor(id).monitor.paused_until = a<number>('minutes') ? Date.now() + a<number>('minutes') * 60000 : null;
                return;
            case 'monitor_check_now': {
                const m = monitor(id), result = { monitor_id: id, ts_ms: Date.now(), status: 'up', latency_ms: 42, message: 'Comprobación ficticia correcta' };
                m.status = 'up';
                m.last = result;
                await emit('monitor://result', result);
                return { status: 'up', latency_ms: 42, message: 'HTTP 200' };
            }
            case 'monitor_test': return { status: 'up', latency_ms: 38, message: 'Comprobación ficticia correcta' };
            case 'monitor_events': return [];
            case 'channels_list': return copy(channels);
            case 'channel_save': {
                const input = a<ChannelInput>('input'), old = channels.find(c => c.id === id);
                return save(channels, id, { kind: input.kind, name: input.name, config: input.config, has_secret: !!input.secret || !!old?.has_secret, enabled: input.enabled });
            }
            case 'channel_delete': return remove(channels, id);
            case 'channel_test': return;
            case 'zabbix_servers_list': return copy(servers);
            case 'zabbix_server_save': {
                const input = a<ZabbixServerInput>('input');
                if (!/^https?:\/\//.test(input.url))
                    error('zabbix_http');
                if (input.token === 'invalid')
                    error('zabbix_token');
                const value = save(servers, id, { name: input.name, url: input.url, verify_tls: input.verify_tls, poll_interval_secs: input.poll_interval_secs, min_severity_notify: input.min_severity_notify, has_token: !!input.token || !!servers.find(server => server.id === id)?.has_token, api_version: '7.0.22' });
                const old = problems.find(p => p.server_id === value.id);
                if (old)
                    old.server_name = value.name;
                else
                    problems.push({ server_id: value.id, server_name: value.name, ok: true, error: null, fetched_at: Date.now(), problems: [] });
                return value;
            }
            case 'zabbix_server_delete':
                remove(servers, id);
                {
                    const index = problems.findIndex(p => p.server_id === id);
                    if (index >= 0)
                        problems.splice(index, 1);
                }
                return;
            case 'zabbix_problems': return copy(problems);
            case 'zabbix_host_problems': return copy(problems.map(p => ({ ...p, problems: p.problems.filter(problem => links.some(l => l.host_id === a('hostId') && l.zabbix_server_id === p.server_id && problem.hosts.some(h => h.hostid === l.zabbix_hostid))) })));
            case 'zabbix_update_problems': {
                const mode = new URL(window.location.href).searchParams.get('zabbixFailure');
                if (mode === 'server' && a('serverId') === 'zabbix-b') error('zabbix_http', 'Zabbix B no responde');
                const update = a<ZProblemUpdate>('update'), result: ZUpdateResult = { done: [], failed: [] };
                const server = problems.find(p => p.server_id === a('serverId'));
                for (const eventid of a<string[]>('eventids')) {
                    const problem = server?.problems.find(p => p.eventid === eventid);
                    if (!problem || (mode === 'partial' && eventid === '01') || (update.close && !problem.can_close)) {
                        result.failed.push({ eventid, error: !problem ? 'No permissions to referred object or it does not exist!' : 'No permissions to acknowledge problem.' });
                        continue;
                    }
                    if (update.acknowledge) problem.acknowledged = true;
                    result.done.push(eventid);
                    if (update.close) setTimeout(() => {
                        if (server) { server.problems = server.problems.filter(p => p.eventid !== eventid); if (context.unlocked()) void emit('zabbix://problems', copy(server)); }
                    }, 2500);
                }
                return result;
            }
            case 'zabbix_hosts': return copy(zHosts);
            case 'zabbix_items': return copy([{ itemid: 'cpu', hostid: a('hostid'), name: 'CPU utilizada', key: 'system.cpu.util', lastvalue: '78', lastclock: Math.floor(Date.now() / 1000), units: '%', value_type: 0 }, { itemid: 'load', hostid: a('hostid'), name: 'Carga del sistema', key: 'system.cpu.load', lastvalue: '2.4', lastclock: Math.floor(Date.now() / 1000), units: '', value_type: 0 }, { itemid: 'version', hostid: a('hostid'), name: 'Versión del agente', key: 'agent.version', lastvalue: '7.0.22', lastclock: Math.floor(Date.now() / 1000), units: '', value_type: 1 }].filter(item => !a<string>('search') || item.name.toLowerCase().includes(a<string>('search').toLowerCase())));
            case 'zabbix_series': return Array.from({ length: 160 }, (_, i) => ({ clock: Math.round(a<number>('from') + (a<number>('to') - a<number>('from')) * i / 159), value: a<{
                    itemid: string;
                }>('item').itemid === 'load' ? 2 + i / 160 + Math.sin(i) * .1 : 60 + i / 8 + Math.sin(i * 1.8) * 4, min: null, max: null }));
            case 'zabbix_links_list': return copy(links);
            case 'zabbix_link_set': {
                const i = links.findIndex(l => l.host_id === a('hostId') && l.zabbix_server_id === a('serverId'));
                if (i >= 0)
                    links.splice(i, 1);
                if (a('zabbixHostid'))
                    links.push({ host_id: a('hostId'), zabbix_server_id: a('serverId'), zabbix_hostid: a('zabbixHostid'), match_kind: 'manual' });
                return;
            }
            case 'zabbix_auto_link': {
                let count = 0;
                for (const host of context.hosts) {
                    const match = zHosts.find(h => h.host === host.name || h.addresses.includes(host.address));
                    if (match && !links.some(l => l.host_id === host.id && l.zabbix_server_id === a('serverId'))) {
                        links.push({ host_id: host.id, zabbix_server_id: a('serverId'), zabbix_hostid: match.hostid, match_kind: 'auto' });
                        count++;
                    }
                }
                return count;
            }
            case 'automations_list': return copy(automations);
            case 'automation_save': {
                const input = a<AutomationInput>('input');
                if (input.schedule)
                    cron(input.schedule);
                return save(automations, id, { ...input, last_scheduled_at: null });
            }
            case 'automation_delete': return remove(automations, id);
            case 'cron_preview': return cron(a('expr'));
            case 'automation_preview': {
                const variables = a<Record<string, string>>('variables');
                return { hosts: resolveTargets(a('targets')).map(h => ({ host_id: h.id, name: h.name, address: h.address })), steps: a<Step[]>('steps').map((step, i) => `${i + 1}. ${step.kind}: ${render(Object.values(step.config).join(' · '), variables)}`), variables, next_run: a<string>('schedule') ? cron(a('schedule'))[0] : null };
            }
            case 'automation_run': {
                const automation = automations.find(item => item.id === id) ?? error('not_found'), hosts = resolveTargets(automation.targets);
                if (!hosts.length)
                    error('no_targets');
                const runId = uiId();
                const run: AutomationRun = { id: runId, automation_id: id, trigger_kind: 'manual', status: 'running', started_at: Date.now(), finished_at: null };
                runs.unshift(run);
                const rows = hosts.map(h => ({ run_id: runId, host_id: h.id, host_name: h.name, status: 'running', exit_code: null, output: '', started_at: Date.now(), finished_at: null } as RunHost));
                runHosts.set(runId, rows);
                for (const row of rows)
                    await emit('automation://host', copy(row));
                let step = 0;
                const timer = setInterval(async () => { if (!context.unlocked())
                    return; step++; for (const [i, row] of rows.entries()) {
                    if (row.status !== 'running')
                        continue;
                    const chunk = step === 1 ? '[1/3] Comprobando servicio…\nnginx activo\n' : step === 2 ? '[2/3] Transfiriendo app.tar.gz…\n' : step === 3 ? '[3/3] Condición satisfecha: código 0\n' : 'Despliegue completado\n';
                    row.output += chunk;
                    await emit('automation://output', { run_id: runId, host_id: row.host_id, chunk });
                    if (step >= 3 + i) {
                        row.status = 'ok';
                        row.exit_code = 0;
                        row.finished_at = Date.now();
                        await emit('automation://host', copy(row));
                    }
                } if (rows.every(r => r.status === 'ok')) {
                    clearInterval(timer);
                    timers.delete(runId);
                    run.status = 'ok';
                    run.finished_at = Date.now();
                    await emit('automation://run', { run_id: runId, automation_id: id, status: 'ok' });
                } }, 800);
                timers.set(runId, timer);
                return runId;
            }
            case 'automation_cancel': {
                const runId = a<string>('runId'), run = runs.find(r => r.id === runId);
                if (run) {
                    clearInterval(timers.get(runId));
                    timers.delete(runId);
                    run.status = 'cancelled';
                    run.finished_at = Date.now();
                    for (const host of runHosts.get(runId) || [])
                        if (host.status === 'running') {
                            host.status = 'cancelled';
                            host.finished_at = Date.now();
                            await emit('automation://host', copy(host));
                        }
                    await emit('automation://run', { run_id: runId, automation_id: run.automation_id, status: 'cancelled' });
                }
                return;
            }
            case 'automation_runs': return copy(runs.filter(r => !a('automationId') || r.automation_id === a('automationId')));
            case 'automation_run_hosts': return copy(runHosts.get(a('runId')) || []);
            case 'snippets_list': return copy(snippets);
            case 'snippet_save': return save(snippets, id, a<SnippetInput>('input'));
            case 'snippet_delete': return remove(snippets, id);
            case 'snippet_render': return render(a('script'), a('variables'));
            case 'update_check': return { version: '0.2.0-beta.1', current_version: '0.1.0-beta.1', notes: 'Novedades\n\n• Explorador SFTP y cola de transferencias.\n• Monitoreo con cobertura y eventos.\n• Zabbix y automatizaciones.\n\nVersión ficticia para validar la interfaz.', date: '2026-12-21' };
            case 'update_install': return;
            default: throw new Error(`Unhandled operations mock command: ${cmd}`);
        }
    }
    return { handles: (cmd: string) => commands.has(cmd), call };
}
