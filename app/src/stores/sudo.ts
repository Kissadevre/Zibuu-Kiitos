import { ref } from 'vue';
import { defineStore } from 'pinia';
import { server, isBackendError } from '../api';
import { retryWithSudo } from '../utils/sudo';

export const useSudo = defineStore('sudo', () => {
  const current = ref<{ hostId: string; wrong: boolean }>(), busy = ref(false), error = ref('');
  const queue: { hostId: string; wrong: boolean; resolve: () => void; reject: (e: unknown) => void }[] = [];
  let generation = 0;
  function next() { current.value = queue[0] && { hostId: queue[0].hostId, wrong: queue[0].wrong }; error.value = current.value?.wrong ? 'sudo_wrong_password' : ''; }
  function request(hostId: string, wrong: boolean) {
    return new Promise<void>((resolve, reject) => { queue.push({ hostId, wrong, resolve, reject }); if (queue.length === 1) next(); });
  }
  function run<T>(hostId: string, action: () => Promise<T>) {
    const ticket = generation;
    return retryWithSudo(async () => {
      if (ticket !== generation) throw { code: 'cancelled', detail: '' };
      return action();
    }, wrong => {
      // Locked (or reset) while the action ran: never prompt over the lock screen.
      if (ticket !== generation) return Promise.reject({ code: 'cancelled', detail: '' });
      return request(hostId, wrong);
    });
  }
  async function submit(password: string, remember: boolean) {
    const item = queue[0]; if (!item || busy.value) return;
    busy.value = true; error.value = '';
    try {
      await server.sudoSetPassword(item.hostId, password, remember);
      if (queue[0] !== item) return;
      queue.shift(); item.resolve(); next();
    } catch (e) { if (queue[0] === item) error.value = isBackendError(e) ? e.code : 'sudo_command'; }
    finally { busy.value = false; }
  }
  function cancel() { if (busy.value) return; queue.shift()?.reject({ code: 'cancelled', detail: '' }); next(); }
  function reset() { generation++; for (const item of queue.splice(0)) item.reject({ code: 'cancelled', detail: '' }); current.value = undefined; error.value = ''; }
  return { current, busy, error, run, submit, cancel, reset };
});
