import { afterEach, describe, expect, it, vi } from 'vitest';
import { computed, createApp, h, nextTick, ref, type App } from 'vue';
import { createPinia } from 'pinia';
import { i18n } from '../src/i18n';
import { zabbix } from '../src/api';
import { useWorkspace } from '../src/stores/workspace';
import { useOperations } from '../src/stores/operations';
import { useZabbixProblems, problemKey, type ProblemRow } from '../src/composables/useZabbixProblems';

let app: App | undefined;
let root: HTMLDivElement | undefined;
afterEach(() => { app?.unmount(); root?.remove(); vi.restoreAllMocks(); vi.useRealTimers(); });
function mount() {
    vi.useFakeTimers();
    const rows = ref<ProblemRow[]>([
        { server: { server_id: 'a', server_name: 'A', ok: true, error: null, fetched_at: 0, problems: [] }, problem: { eventid: '1', objectid: 't1', name: 'CPU', severity: 4, clock: 0, acknowledged: false, suppressed: false, can_close: true, opdata: '', hosts: [] } },
        { server: { server_id: 'b', server_name: 'B', ok: true, error: null, fetched_at: 0, problems: [] }, problem: { eventid: '1', objectid: 't2', name: 'Disco', severity: 3, clock: 0, acknowledged: false, suppressed: false, can_close: false, opdata: '', hosts: [] } },
    ]);
    let bulk!: ReturnType<typeof useZabbixProblems>;
    let workspace!: ReturnType<typeof useWorkspace>;
    const refresh = vi.fn(async () => {});
    root = document.createElement('div'); document.body.append(root);
    app = createApp({ setup() {
        workspace = useWorkspace(); workspace.vault.unlocked = true;
        bulk = useZabbixProblems(computed(() => rows.value), computed(() => rows.value), refresh);
        return () => h('div');
    } });
    app.use(createPinia()).use(i18n).mount(root);
    return { bulk, rows, refresh, workspace };
}

describe('Zabbix bulk updates', () => {
    it('disables closing for 60 seconds even when Zabbix keeps the accepted row, with a refresh at 3 seconds', async () => {
        const { bulk, rows, refresh } = mount();
        vi.spyOn(zabbix, 'updateProblems').mockResolvedValue({ done: ['1'], failed: [] });
        bulk.open('close', rows.value[0]); await bulk.submit();
        expect(bulk.closing.value.has(problemKey(rows.value[0]!))).toBe(true);
        expect(bulk.selectedRows.value).toHaveLength(0);
        expect(refresh).toHaveBeenCalledTimes(1);
        await vi.advanceTimersByTimeAsync(3000); expect(refresh).toHaveBeenCalledTimes(2);
        await vi.advanceTimersByTimeAsync(56999); expect(bulk.closing.value.size).toBe(1);
        await vi.advanceTimersByTimeAsync(1); expect(bulk.closing.value.size).toBe(0);
        expect(bulk.selectable.value).toHaveLength(2);
    });
    it('keeps server failures selected while another server succeeds even if the first rejects', async () => {
        const { bulk } = mount();
        vi.spyOn(zabbix, 'updateProblems').mockRejectedValueOnce({ code: 'zabbix_http', detail: 'Servidor A sin conexión' }).mockResolvedValueOnce({ done: ['1'], failed: [] });
        bulk.toggleAll(); bulk.open('acknowledge'); await bulk.submit(); await nextTick();
        expect(bulk.result.value).toMatchObject({ done: 1, failed: [{ name: 'CPU', server: 'A', error: 'Servidor A sin conexión' }] });
        expect(bulk.selectedRows.value.map(row => row.server.server_id)).toEqual(['a']);
    });
    it('sends one close and one acknowledge-only batch on the same server, with independent options', async () => {
        const { bulk, rows } = mount();
        rows.value[1]!.server = rows.value[0]!.server;
        rows.value[1]!.problem.eventid = '2';
        const update = vi.spyOn(zabbix, 'updateProblems').mockImplementation(async (_id, ids) => ({ done: ids, failed: [] }));
        bulk.toggleAll(); bulk.open('close'); bulk.alsoAcknowledge.value = false; bulk.acknowledgeOthers.value = true;
        await bulk.submit();
        expect(update.mock.calls).toEqual([
            ['a', ['1'], { acknowledge: false, close: true, message: null }],
            ['a', ['2'], { acknowledge: true, close: false, message: null }],
        ]);
    });
    it('blocks duplicate requests and clears data when locked during a pending request', async () => {
        const { bulk, rows, workspace, refresh } = mount();
        let release!: (value: { done: string[]; failed: [] }) => void;
        const update = vi.spyOn(zabbix, 'updateProblems').mockImplementation(() => new Promise(resolve => { release = resolve; }));
        bulk.open('close', rows.value[0]); const submitting = bulk.submit();
        await bulk.submit(); expect(update).toHaveBeenCalledTimes(1);
        workspace.vault.unlocked = false; await nextTick();
        release({ done: ['1'], failed: [] }); await submitting;
        expect(bulk.result.value).toBeUndefined(); expect(bulk.action.value).toBe('');
        expect(bulk.selected.value.size).toBe(0); expect(bulk.closing.value.size).toBe(0); expect(refresh).not.toHaveBeenCalled();
    });
    it('keeps the failed selection while the server does not answer, and drops it once the problem is gone', async () => {
        const { bulk, rows } = mount(), operations = useOperations();
        const failing = rows.value[0]!, other = rows.value[1]!;
        vi.spyOn(zabbix, 'updateProblems').mockRejectedValue({ code: 'zabbix_http', detail: 'sin conexión' });
        bulk.open('acknowledge', failing); await bulk.submit();
        // The refresh fails too: the server lists nothing.
        operations.problems = [{ ...failing.server, ok: false, error: 'sin conexión' }, other.server];
        rows.value = [other]; await nextTick();
        expect(bulk.selectedRows.value).toHaveLength(0);
        operations.problems = [failing.server, other.server];
        rows.value = [failing, other]; await nextTick();
        expect(bulk.selectedRows.value.map(problemKey)).toEqual([problemKey(failing)]);
        rows.value = [other]; await nextTick();
        rows.value = [failing, other]; await nextTick();
        expect(bulk.selectedRows.value).toHaveLength(0);
    });
});
