import { ref } from 'vue';
import { defineStore } from 'pinia';
import type { SettingsSection } from '../utils/navigation';

export const useNavigation = defineStore('navigation', () => {
    const collapsed = ref(false), settingsSection = ref<SettingsSection>('security');
    return { collapsed, settingsSection };
});
