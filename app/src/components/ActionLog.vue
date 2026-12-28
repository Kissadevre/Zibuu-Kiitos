<script setup lang="ts">
import { formatDateTime } from '../utils/locale';
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { server, type AuditEntry } from '../api';
import { useWorkspace } from '../stores/workspace';
import UiButton from './UiButton.vue';
const { t, te } = useI18n(), s = useWorkspace(), host = ref(''), module = ref(''), onlyErrors = ref(false), text = ref(''), rows = ref<AuditEntry[]>([]), busy = ref(false), failed = ref(false);
const modules = computed(() => [...new Set(['editor', 'docker', 'system', 'minecraft', ...rows.value.map(row => row.module)])]);
function actionLabel(action: string) { const key = `audit.actions.${action}`; return te(key) ? t(key) : action; }
let generation = 0;
async function load() {
  const ticket = ++generation; busy.value = true; failed.value = false;
  try { const value = await server.auditList({ host_id: host.value || null, module: module.value || null, ok: onlyErrors.value ? false : null, text: text.value || null, limit: 1000 }); if (ticket === generation) rows.value = value.sort((a, b) => b.ts - a.ts); }
  catch (e) { if (ticket === generation) { failed.value = true; s.error(e); } }
  finally { if (ticket === generation) busy.value = false; }
}
watch([host, module, onlyErrors, text], () => void load(), { immediate: true });
onBeforeUnmount(() => { generation++; });
</script>
<template>
  <section class="card settings-card action-log">
    <header class="view-header"><div><h2>{{ t('audit.title') }}</h2><p>{{ t('audit.description') }}</p></div><UiButton :label="t('app.refresh')" :loading="busy" @click="load" /></header>
    <div class="audit-filters"><label class="field"><span>{{ t('audit.host') }}</span><span class="select-control"><select v-model="host"><option value="">{{ t('app.all') }}</option><option v-for="h in s.hosts" :key="h.id" :value="h.id">{{ h.name }}</option></select></span></label><label class="field"><span>{{ t('audit.module') }}</span><span class="select-control"><select v-model="module"><option value="">{{ t('app.all') }}</option><option v-for="m in modules" :key="m" :value="m">{{ t(`audit.modules.${m}`, m) }}</option></select></span></label><label class="field"><span>{{ t('audit.search') }}</span><input v-model="text" type="search" /></label><label class="check-label"><input v-model="onlyErrors" type="checkbox" />{{ t('audit.onlyErrors') }}</label></div>
    <div class="table-frame" :aria-busy="busy"><table><thead><tr><th>{{ t('audit.date') }}</th><th>{{ t('audit.host') }}</th><th>{{ t('audit.action') }}</th><th>{{ t('audit.result') }}</th></tr></thead><tbody><tr v-for="row in rows" :key="row.id"><td class="muted">{{ formatDateTime(row.ts) }}</td><td>{{ row.host_name }}</td><td><strong>{{ actionLabel(row.action) }}</strong><div class="muted">{{ t(`audit.modules.${row.module}`, row.module) }}</div><div class="mono break">{{ row.target }}</div><details v-if="row.detail"><summary>{{ t('app.details') }}</summary><pre class="validation-output">{{ row.detail }}</pre></details></td><td><span :class="row.ok ? 'success-text' : 'danger-text'">{{ t(row.ok ? 'audit.ok' : 'audit.failed') }}</span></td></tr></tbody></table><p v-if="!rows.length" class="empty-inline" role="status">{{ t(busy ? 'app.loading' : failed ? 'app.error' : 'audit.empty') }}</p></div>
  </section>
</template>
