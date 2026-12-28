import { computed, ref, watch, type ComputedRef } from 'vue';
import { storeToRefs } from 'pinia';
import { useI18n } from 'vue-i18n';
import { zabbix, isBackendError } from '../api';
import type { ServerProblems, ZProblem } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { useOperations } from '../stores/operations';
import { useZabbixProblemState } from '../stores/zabbixProblems';

export type ProblemRow = { server: ServerProblems; problem: ZProblem };
export const problemKey = (row: ProblemRow) => JSON.stringify([row.server.server_id, row.problem.eventid]);
const serverOf = (key: string) => (JSON.parse(key) as [string, string])[0];

export function useZabbixProblems(rows: ComputedRef<ProblemRow[]>, allRows: ComputedRef<ProblemRow[]>, refresh: () => Promise<void>) {
    const { t } = useI18n(), s = useWorkspace(), o = useOperations(), state = useZabbixProblemState();
    const { selected, closing, updating, result, generation } = storeToRefs(state);
    const action = ref<'' | 'acknowledge' | 'close'>(''), targets = ref<string[]>([]);
    const message = ref(''), alsoAcknowledge = ref(true), acknowledgeOthers = ref(false);
    let anchor = '';
    // A server that does not answer lists nothing: its problems are not gone.
    const unreachable = computed(() => new Set(o.problems.filter(server => !server.ok).map(server => server.server_id)));
    const selectable = computed(() => rows.value.filter(row => !closing.value.has(problemKey(row))));
    const selectedRows = computed(() => selectable.value.filter(row => selected.value.has(problemKey(row))));
    const allSelected = computed(() => !!selectable.value.length && selectedRows.value.length === selectable.value.length);
    const indeterminate = computed(() => !!selectedRows.value.length && !allSelected.value);
    const dialogRows = computed(() => selectedRows.value.filter(row => targets.value.includes(problemKey(row))));
    const closable = computed(() => dialogRows.value.filter(row => row.problem.can_close));
    const serverSummary = computed(() => [...new Set(dialogRows.value.map(row => row.server.server_name))].join(', '));
    const confirmLabel = computed(() => t(action.value === 'close' ? 'zabbix.confirmClose' : 'zabbix.confirmAcknowledge', { count: action.value === 'close' ? closable.value.length : dialogRows.value.length }));
    watch(selectable, visible => {
        const keys = new Set(visible.map(problemKey));
        selected.value = new Set([...selected.value].filter(key => keys.has(key) || unreachable.value.has(serverOf(key))));
        if (!keys.has(anchor)) anchor = '';
    });
    watch(allRows, current => {
        const keys = new Set(current.map(problemKey));
        closing.value = new Map([...closing.value].filter(([key, until]) => (keys.has(key) || unreachable.value.has(serverOf(key))) && until > Date.now()));
    });
    watch(() => s.vault.unlocked, unlocked => { if (!unlocked) action.value = ''; });
    function toggle(row: ProblemRow, event: MouseEvent) {
        const key = problemKey(row), next = new Set(selected.value), checked = (event.target as HTMLInputElement).checked;
        const start = selectable.value.findIndex(item => problemKey(item) === anchor), end = selectable.value.findIndex(item => problemKey(item) === key);
        const range = event.shiftKey && start >= 0 ? selectable.value.slice(Math.min(start, end), Math.max(start, end) + 1) : [row];
        for (const item of range) { if (checked) next.add(problemKey(item)); else next.delete(problemKey(item)); }
        selected.value = next; anchor = key;
    }
    function toggleAll() { selected.value = allSelected.value ? new Set() : new Set(selectable.value.map(problemKey)); anchor = ''; }
    function clear() { selected.value = new Set(); anchor = ''; }
    function open(kind: 'acknowledge' | 'close', row?: ProblemRow) {
        if (updating.value) return;
        if (row) selected.value.add(problemKey(row));
        targets.value = (row ? [row] : selectedRows.value).map(problemKey);
        action.value = kind; message.value = ''; alsoAcknowledge.value = true; acknowledgeOthers.value = false;
    }
    async function submit() {
        if (updating.value || !s.vault.unlocked || !dialogRows.value.length || (action.value === 'close' && !closable.value.length)) return;
        updating.value = true;
        const ticket = generation.value;
        const close = action.value === 'close', acknowledge = !close || alsoAcknowledge.value;
        const batches = new Map<string, { serverId: string; close: boolean; rows: ProblemRow[] }>();
        for (const row of dialogRows.value) {
            const shouldClose = close && row.problem.can_close;
            if (close && !shouldClose && !acknowledgeOthers.value) continue;
            const key = JSON.stringify([row.server.server_id, shouldClose]);
            if (!batches.has(key)) batches.set(key, { serverId: row.server.server_id, close: shouldClose, rows: [] });
            batches.get(key)!.rows.push(row);
        }
        const outcome: NonNullable<typeof result.value> = { done: 0, failed: [] };
        try {
            await Promise.all([...batches.values()].map(async batch => {
                try {
                    const response = await zabbix.updateProblems(batch.serverId, batch.rows.map(row => row.problem.eventid), { acknowledge: batch.close ? acknowledge : true, close: batch.close, message: message.value.trim() || null });
                    if (ticket !== generation.value || !s.vault.unlocked) return;
                    for (const row of batch.rows) {
                        if (response.done.includes(row.problem.eventid)) {
                            outcome.done++; selected.value.delete(problemKey(row));
                            if (batch.close) state.markClosing(problemKey(row));
                        } else {
                            const error = response.failed.find(item => item.eventid === row.problem.eventid)?.error || t('zabbix.noResult');
                            selected.value.add(problemKey(row));
                            outcome.failed.push({ key: problemKey(row), name: row.problem.name, server: row.server.server_name, error });
                        }
                    }
                } catch (error) {
                    if (ticket !== generation.value || !s.vault.unlocked) return;
                    const detail = isBackendError(error) ? error.detail || t(`errors.${error.code}`) : String(error);
                    for (const row of batch.rows) { selected.value.add(problemKey(row)); outcome.failed.push({ key: problemKey(row), name: row.problem.name, server: row.server.server_name, error: detail }); }
                }
            }));
            if (ticket !== generation.value || !s.vault.unlocked) return;
            result.value = outcome; action.value = '';
            await refresh();
            if (close && closing.value.size) state.refreshLater(refresh);
        } finally { updating.value = false; }
    }
    return { selected, selectedRows, closing, action, message, alsoAcknowledge, acknowledgeOthers, updating, result, dialogRows, closable, serverSummary, confirmLabel, allSelected, indeterminate, selectable, toggle, toggleAll, clear, open, submit };
}
