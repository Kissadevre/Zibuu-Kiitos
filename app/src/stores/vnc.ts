import { defineStore } from 'pinia';
import { ref } from 'vue';
import { vnc } from '../api';
import type { VncDesktopView, VncMosaic } from '../bindings';
export const useVnc = defineStore('vnc', () => {
  const desktops = ref<VncDesktopView[]>([]), mosaics = ref<VncMosaic[]>([]), section = ref<'desktops' | 'mosaics'>('desktops');
  const loaded = ref(false);
  let generation = 0;
  async function load() {
    const ticket = ++generation, [d, m] = await Promise.all([vnc.list(), vnc.mosaics()]);
    if (ticket === generation) { desktops.value = d; mosaics.value = m; loaded.value = true; }
  }
  function reset() { generation++; loaded.value = false; desktops.value = []; mosaics.value = []; section.value = 'desktops'; }
  return { loaded, desktops, mosaics, section, load, reset };
});
