import { defineStore } from 'pinia';
import { ref, watch } from 'vue';
import { useWorkspace } from './workspace';

/** State of the bulk actions. It outlives the Zabbix view, which is unmounted
 *  when another tab is active: an update in progress cannot be sent twice. */
export const useZabbixProblemState = defineStore('zabbixProblems', () => {
    const s = useWorkspace();
    const viewTab = ref('problems'), severity = ref(''), search = ref(''), itemsSearch = ref(''), hours = ref(1), hostId = ref(''), itemId = ref('');
    /** Keys of `problemKey`. */
    const selected = ref(new Set<string>());
    /** Accepted by Zabbix, still listed there: key → when to stop waiting. */
    const closing = ref(new Map<string, number>());
    const updating = ref(false);
    const result = ref<{ done: number; failed: { key: string; name: string; server: string; error: string }[] }>();
    /** Changes when the vault is locked: late answers are ignored. */
    const generation = ref(0);
    let retry: ReturnType<typeof setTimeout> | undefined;
    function markClosing(key: string) {
        const until = Date.now() + 60000;
        closing.value.set(key, until);
        setTimeout(() => { if (closing.value.get(key) === until) closing.value.delete(key); }, 60000);
    }
    function refreshLater(refresh: () => Promise<void>) {
        clearTimeout(retry);
        retry = setTimeout(() => { if (s.vault.unlocked && s.isEnabled('zabbix')) void refresh(); }, 3000);
    }
    watch(() => s.vault.unlocked, unlocked => {
        if (unlocked) return;
        generation.value++; clearTimeout(retry);
        viewTab.value = 'problems'; severity.value = ''; search.value = ''; itemsSearch.value = ''; hours.value = 1; hostId.value = ''; itemId.value = '';
        selected.value = new Set(); closing.value = new Map(); result.value = undefined;
    });
    return { viewTab, severity, search, itemsSearch, hours, hostId, itemId, selected, closing, updating, result, generation, markClosing, refreshLater };
});
