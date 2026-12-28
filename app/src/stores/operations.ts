import { defineStore } from 'pinia';
import { computed, ref, watch } from 'vue';
import * as api from '../api';
import type { MonitorSummary, ServerProblems, TransferEvent, ConflictInfo, RunHost, RunFinished, UpdateInfo } from '../bindings';
import { useWorkspace } from './workspace';
import { i18n } from '../i18n';
export const useOperations = defineStore('operations', () => {
    const s = useWorkspace();
    const monitors = ref<MonitorSummary[]>([]), problems = ref<ServerProblems[]>([]), transfers = ref<Record<string, TransferEvent>>({});
    const monitorsLoaded = ref(false), problemsLoaded = ref(false);
    const activeTransfers = ref(0), monitorGroup = ref(''), zabbixServer = ref('');
    const conflicts = ref<{
        request_id: string;
        info: ConflictInfo;
    }[]>([]);
    const runHosts = ref<Record<string, Record<string, RunHost>>>({}), finished = ref<Record<string, RunFinished>>({});
    const update = ref<UpdateInfo | null>(null), showUpdate = ref(false);
    const runningAutomations = computed(() => Object.entries(runHosts.value).some(([id, hosts]) => !finished.value[id] && Object.values(hosts).some(host => host.status === 'running')));
    let moduleGeneration = 0;
    watch(() => s.settings?.disabled_modules, () => {
        moduleGeneration++;
        if (!s.isEnabled('monitoring')) { monitors.value = []; monitorsLoaded.value = false; monitorGroup.value = ''; }
        if (!s.isEnabled('zabbix')) { problems.value = []; problemsLoaded.value = false; zabbixServer.value = ''; }
        if (!s.isEnabled('sftp')) { transfers.value = {}; activeTransfers.value = 0; }
    }, { deep: true, flush: 'sync' });
    const up = computed(() => monitors.value.filter(m => m.status === 'up').length);
    const problemCount = computed(() => problems.value.reduce((n, p) => n + p.problems.length, 0));
    const listeners: (() => void)[] = [];
    let started = false, loading = false, updateChecked = false;
    async function refresh() {
        if (!s.vault.unlocked || loading)
            return;
        loading = true;
        const generation = moduleGeneration;
        try {
            const result = await Promise.all([
                s.isEnabled('monitoring') ? api.monitors.list() : Promise.resolve([]),
                s.isEnabled('zabbix') ? api.zabbix.problems(false) : Promise.resolve([]),
                s.isEnabled('sftp') ? api.sftp.active() : Promise.resolve(0),
            ]);
            if (s.vault.unlocked && generation === moduleGeneration) {
                [monitors.value, problems.value, activeTransfers.value] = result;
                monitorsLoaded.value = s.isEnabled('monitoring'); problemsLoaded.value = s.isEnabled('zabbix');
            }
        }
        catch (e) {
            if (generation === moduleGeneration && s.vault.unlocked && (!api.isBackendError(e) || e.code !== 'locked'))
                s.error(e);
        }
        finally {
            loading = false;
        }
    }
    async function checkUpdate(silent = false) {
        try {
            update.value = await api.updates.check();
            if (update.value) {
                if (silent)
                    s.notify(i18n.global.t('updates.available', { version: update.value.version }));
                else
                    showUpdate.value = true;
            }
            else if (!silent)
                s.notify(i18n.global.t('updates.current'));
        }
        catch (e) {
            if (!silent)
                s.error(e);
        }
    }
    async function startupUpdate() {
        if (!updateChecked && s.settings?.check_updates && s.vault.unlocked) {
            updateChecked = true;
            await checkUpdate(true);
        }
    }
    async function start() {
        if (started)
            return;
        started = true;
        const on = async (subscription: Promise<() => void>) => { const off = await subscription; if (started)
            listeners.push(off);
        else
            off(); };
        await Promise.all([
            on(api.events.onTransfer(e => {
                if (!s.vault.unlocked || !s.isEnabled('sftp')) return;
                transfers.value[e.id] = e;
                activeTransfers.value = Object.values(transfers.value).filter(t => ['queued', 'running', 'paused'].includes(t.state)).length;
            })),
            on(api.events.onTransferConflict(p => {
                if (s.vault.unlocked)
                    conflicts.value.push(p);
                else
                    void api.app.answerPrompt(p.request_id, { kind: 'conflict', decision: { policy: 'skip', apply_to_all: false } }).catch(() => { });
            })),
            on(api.events.onMonitorResult(e => {
                if (!s.vault.unlocked || !s.isEnabled('monitoring')) return;
                const summary = monitors.value.find(m => m.monitor.id === e.monitor_id);
                if (!summary)
                    return;
                summary.status = e.status;
                summary.last = { ts_ms: e.ts_ms, status: e.status, latency_ms: e.latency_ms, message: e.message };
                summary.recent = [...summary.recent.slice(-79), summary.last];
            })),
            on(api.events.onZabbixProblems(e => {
                if (!s.vault.unlocked || !s.isEnabled('zabbix')) return;
                const i = problems.value.findIndex(p => p.server_id === e.server_id);
                if (i >= 0)
                    problems.value[i] = e;
                else
                    problems.value.push(e);
            })),
            on(api.events.onRunHost(e => {
                const hosts = runHosts.value[e.run_id] ??= {};
                const old = hosts[e.host_id];
                hosts[e.host_id] = { ...old, ...e, output: old?.output ?? '', started_at: old?.started_at ?? Date.now(), finished_at: e.status === 'running' ? null : Date.now() };
            })),
            on(api.events.onRunOutput(e => {
                const hosts = runHosts.value[e.run_id] ??= {};
                const host = hosts[e.host_id] ??= { run_id: e.run_id, host_id: e.host_id, host_name: s.hosts.find(h => h.id === e.host_id)?.name ?? e.host_id, status: 'running', exit_code: null, output: '', started_at: Date.now(), finished_at: null };
                host.output = (host.output + e.chunk).slice(-200000);
            })),
            on(api.events.onRunFinished(e => { finished.value[e.run_id] = e; })),
        ]);
    }
    function onLock() {
        for (const p of conflicts.value)
            void api.app.answerPrompt(p.request_id, { kind: 'conflict', decision: { policy: 'skip', apply_to_all: false } }).catch(() => { });
        conflicts.value = [];
        showUpdate.value = false;
    }
    function stop() { started = false; listeners.splice(0).forEach(off => off()); }
    return { monitorsLoaded, problemsLoaded, runningAutomations, monitors, problems, transfers, activeTransfers, monitorGroup, zabbixServer, conflicts, runHosts, finished, update, showUpdate, up, problemCount, refresh, start, stop, onLock, checkUpdate, startupUpdate };
});
