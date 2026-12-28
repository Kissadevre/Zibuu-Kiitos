<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { languages } from '../i18n';
defineProps<{ modelValue: string; disabled?: boolean }>();
const emit = defineEmits<{ 'update:modelValue': [value: string] }>();
const { t } = useI18n();
</script>
<template><label class="field"><span>{{ t('settings.language') }}</span><span class="select-control"><select :value="modelValue" :disabled="disabled" @change="emit('update:modelValue', ($event.target as HTMLSelectElement).value)"><option value="system">{{ t('settings.automaticLanguage') }}</option><option v-for="language in languages" :key="language.code" :value="language.code">{{ language.name }}</option></select></span></label></template>
