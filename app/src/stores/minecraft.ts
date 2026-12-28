import { defineStore } from 'pinia';
import { ref } from 'vue';
import { minecraft } from '../api';
import type { MinecraftServerView } from '../bindings';
export const useMinecraft = defineStore('minecraft', () => {
  const servers = ref<MinecraftServerView[]>([]), selectedId = ref('');
  const loaded = ref(false);
  let generation = 0;
  async function load() { const ticket = ++generation, value = await minecraft.list(); if (ticket === generation) { servers.value = value; loaded.value = true; } }
  function reset() { generation++; loaded.value = false; servers.value = []; selectedId.value = ''; }
  return { loaded, servers, selectedId, load, reset };
});
