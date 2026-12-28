import { ref } from 'vue';
import { defineStore } from 'pinia';
import { uiId } from '../utils/ui';
export const useSystem = defineStore('system', () => {
  const hostId = ref(''), tab = ref<'overview' | 'services' | 'logs'>('overview');
  const requestedJournal = ref<{ id: string; hostId: string; unit: string | null }>();
  function openLogs(host: string, unit: string | null = null) {
    hostId.value = host; tab.value = 'logs'; requestedJournal.value = { id: uiId(), hostId: host, unit };
  }
  function reset() { tab.value = 'overview'; requestedJournal.value = undefined; }
  return { hostId, tab, requestedJournal, openLogs, reset };
});
