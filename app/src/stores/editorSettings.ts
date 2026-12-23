import { ref } from 'vue';
import { defineStore } from 'pinia';

const key = 'kiitos-editor-backup';
export const useEditorSettings = defineStore('editor-settings', () => {
  const backup = ref(window.localStorage.getItem(key) !== 'false');
  function setBackup(value: boolean) { backup.value = value; window.localStorage.setItem(key, String(value)); }
  return { backup, setBackup };
});
