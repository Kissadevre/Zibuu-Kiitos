<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import LogViewer from '../components/LogViewer.vue';
import { useWorkspace } from '../stores/workspace';
import type { LogSource } from '../api';
const { t } = useI18n(), s = useWorkspace(), host = ref('web-01'), needsSudo = ref(false);
const source = computed<LogSource>(() => ({ kind: 'file', path: '/var/log/kiitos-demo.log', sudo: needsSudo.value }));
</script>
<template><section class="page-scroll log-story"><header class="view-header"><div><h1>{{ t('logs.title') }}</h1><p>{{ t('logs.demo') }}</p></div></header><div class="log-toolbar"><label class="field"><span>{{ t('audit.host') }}</span><span class="select-control"><select v-model="host"><option v-for="h in s.hosts" :key="h.id" :value="h.id">{{ h.name }}</option></select></span></label><label class="check-label"><input v-model="needsSudo" type="checkbox" />{{ t('logs.sudo') }}</label></div><LogViewer :hostId="host" :source="source" /></section></template>
