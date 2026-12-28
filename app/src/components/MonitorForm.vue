<script setup lang="ts">
import { computed, ref, reactive, onMounted, onBeforeUnmount } from 'vue';
import { useI18n } from 'vue-i18n';
import { monitors, channels } from '../api';
import type { Monitor, MonitorInput, CheckConfig, CheckOutcome, NotificationChannel, HttpHeader } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { defaultCheck } from '../utils/operations';
import FieldGrid, { type Field } from './FieldGrid.vue';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
import CheckState from './CheckState.vue';
const props = defineProps<{
    monitor?: Monitor;
}>(), emit = defineEmits<{
    close: [
    ];
    saved: [
    ];
}>(), s = useWorkspace(), { t } = useI18n();
const kinds = ['ping', 'tcp', 'http', 'dns', 'tls', 'ssh_command', 'udp', 'snmp', 'database'];
const kind = ref(props.monitor?.kind || 'http'), config = reactive<Record<string, unknown>>({ ...defaultCheck(kind.value), ...JSON.parse(JSON.stringify(props.monitor?.config || {})) });
// Never prefill secrets returned by an older backend or a stale frontend draft.
config.community = '';
config.password = '';
config.headers = [];
const headers = ref(''), available = ref<NotificationChannel[]>([]), result = ref<CheckOutcome>(), busy = ref(false), testing = ref(false);
const draft = reactive<MonitorInput>({ name: props.monitor?.name || '', group_name: props.monitor?.group_name || '', host_id: props.monitor?.host_id || null, config: {}, secret: null, clear_secret: false, interval_secs: props.monitor?.interval_secs ?? 60, timeout_secs: props.monitor?.timeout_secs ?? 10, retries: props.monitor?.retries ?? 2, retry_interval_secs: props.monitor?.retry_interval_secs ?? 5, enabled: props.monitor?.enabled ?? true, reminder_minutes: props.monitor?.reminder_minutes ?? null, channel_ids: [...(props.monitor?.channel_ids || [])] });
function changeKind() { for (const key of Object.keys(config))
    delete config[key]; Object.assign(config, defaultCheck(kind.value)); headers.value = ''; result.value = undefined; }
const field = (key: string, label: string, kind: Field['kind'] = 'text', required = false, min?: number): Field => ({ key, label: `monitoring.${label}`, kind, required, min });
const configFields = computed<Field[]>(() => {
    const host = field('host', 'target', 'text', true), port = field('port', 'port', 'number', true, 1), degraded = field('degraded_ms', 'degradedMs', 'number', false, 1), expected = field('expected', 'expected');
    switch (kind.value) {
        case 'ping': return [host, field('count', 'packets', 'number', true, 1), degraded];
        case 'tcp': return [host, port, degraded];
        case 'http': return [field('url', 'url', 'text', true), { ...field('method', 'method', 'select'), options: ['GET', 'HEAD', 'POST', 'PUT', 'PATCH', 'DELETE'].map(value => ({ value, label: value })) }, field('accepted_status', 'acceptedStatus', 'text', true), degraded, field('keyword', 'keyword'), field('keyword_absent', 'keywordAbsent', 'checkbox'), field('body', 'body', 'textarea'), field('follow_redirects', 'redirects', 'checkbox'), field('verify_tls', 'verifyTls', 'checkbox')];
        case 'dns': return [field('name', 'dnsName', 'text', true), { ...field('record_type', 'record', 'select'), options: ['A', 'AAAA', 'CNAME', 'MX', 'TXT', 'NS', 'SRV'].map(value => ({ value, label: value })) }, field('server', 'resolver'), expected];
        case 'tls': return [host, port, field('sni', 'sni'), field('warn_days', 'warnDays', 'number', true, 1)];
        case 'ssh_command': return [{ ...field('host_id', 'sshHost', 'select', true), options: [{ value: '', label: t('app.select') }, ...s.hosts.map(h => ({ value: h.id, label: h.name }))] }, field('command', 'command', 'textarea', true), field('expected_exit', 'expectedExit', 'number', true), field('expected_output', 'expectedOutput')];
        case 'udp': return [host, port, field('payload', 'payload', 'textarea'), expected];
        case 'snmp': return [host, port, field('community', 'community', 'password'), field('oid', 'oid', 'text', true), expected];
        default: return [{ ...field('engine', 'engine', 'select'), options: [{ value: 'mysql', label: t('monitoring.mysql') }, { value: 'postgres', label: t('monitoring.postgres') }, { value: 'redis', label: t('monitoring.redis') }] }, field('url', 'connectionUrl', 'text', true), field('password', 'dbPassword', 'password'), field('query', 'query', 'textarea')];
    }
});
const timing: Field[] = [field('interval_secs', 'interval', 'number', true, 10), field('timeout_secs', 'timeout', 'number', true, 1), field('retries', 'retries', 'number', true, 0), field('retry_interval_secs', 'retryInterval', 'number', true, 1), field('reminder_minutes', 'reminder', 'number', false, 1)];
function checkConfig(): CheckConfig {
    const value: Record<string, unknown> = { ...config, kind: kind.value };
    for (const key of ['body', 'keyword', 'server', 'expected', 'sni', 'expected_output', 'query'])
        if (key in value && value[key] === '')
            Object.assign(value, { [key]: null });
    if (kind.value === 'http')
        value.headers = headers.value.split('\n').filter(line => line.trim()).map(line => { const at = line.indexOf(':'); if (at < 1)
            throw { code: 'invalid', detail: t('monitoring.headersHint') }; return { name: line.slice(0, at).trim(), value: line.slice(at + 1).trim() } satisfies HttpHeader; });
    return value as CheckConfig;
}
async function test() { testing.value = true; result.value = undefined; try {
    result.value = await monitors.test(checkConfig(), draft.timeout_secs);
}
catch (e) {
    s.error(e);
}
finally {
    testing.value = false;
} }
async function save() { busy.value = true; try {
    await monitors.save(props.monitor?.id ?? null, { ...draft, name: draft.name.trim(), group_name: draft.group_name || null, host_id: kind.value === 'ssh_command' ? String(config.host_id) : draft.host_id, config: checkConfig() });
    emit('saved');
}
catch (e) {
    s.error(e);
}
finally {
    busy.value = false;
} }
onMounted(() => s.run(async () => { available.value = await channels.list(); }));
onBeforeUnmount(() => { headers.value = ''; config.community = ''; config.password = ''; config.headers = []; });
</script>
<template>
  <Modal :title="t(monitor?'monitoring.edit':'monitoring.new')" wide @close="!busy && emit('close')">
    <form id="monitor-form" class="stack" @submit.prevent="save">
      <div class="form-grid">
        <label class="field">
          <span>{{ t('app.name') }}</span>
          <input v-model="draft.name" required autofocus />
        </label>
        <label class="field">
          <span>{{ t('monitoring.kind') }}</span>
          <span class="select-control"><select :aria-label="t('monitoring.kind')" v-model="kind" @change="changeKind">
            <option v-for="value in kinds" :key="value" :value="value">{{ t(`monitoring.kind_${value}`) }}</option>
          </select></span>
        </label>
        <label class="field">
          <span>{{ t('monitoring.group') }}</span>
          <input v-model="draft.group_name" />
        </label>
        <label class="field">
          <span>{{ t('monitoring.linkHost') }}</span>
          <span class="select-control"><select :aria-label="t('monitoring.linkHost')" v-model="draft.host_id">
            <option :value="null">{{ t('app.none') }}</option>
            <option v-for="host in s.hosts" :key="host.id" :value="host.id">{{ host.name }}</option>
          </select></span>
        </label>
      </div>
      <h3>{{ t('monitoring.checkConfig') }}</h3>
      <p v-if="monitor?.has_secret" class="callout">{{ t('monitoring.savedSecret') }}</p>
      <FieldGrid :fields="configFields" :model="config" />
      <label v-if="kind==='http'" class="field">
        <span>{{ t('monitoring.headers') }}</span>
        <textarea v-model="headers" rows="3" autocomplete="off" :placeholder="monitor?.has_secret?t('monitoring.savedPlaceholder'):t('monitoring.headersHint')" />
      </label>
      <label v-if="monitor?.has_secret" class="check">
        <input v-model="draft.clear_secret" type="checkbox" />
        {{ t('monitoring.clearSecret') }}
      </label>
      <h3>{{ t('monitoring.timing') }}</h3>
      <FieldGrid :fields="timing" :model="draft as unknown as Record<string,unknown>" />
      <label class="check">
        <input v-model="draft.enabled" type="checkbox" />
        {{ t('monitoring.enabled') }}
      </label>
      <fieldset class="channel-selection">
        <legend>{{ t('monitoring.channels') }}</legend>
        <label v-for="channel in available" :key="channel.id" class="check">
          <input v-model="draft.channel_ids" type="checkbox" :value="channel.id" />
          {{ channel.name }}
        </label>
        <small v-if="!available.length" class="muted">{{ t('app.empty') }}</small>
      </fieldset>
      <div v-if="result" class="callout" role="status">
        <CheckState :status="result.status" />
        <span>{{ result.latency_ms??'—' }} ms · {{ result.message }}</span>
      </div>
    </form>
    <template #footer>
      <UiButton :label="t('app.cancel')" :disabled="busy" @click="emit('close')" />
      <UiButton :label="t('monitoring.test')" :loading="testing" :disabled="busy" @click="test" />
      <UiButton primary :label="t(monitor ? 'app.save' : 'app.create')" type="submit" form="monitor-form" :loading="busy" />
    </template>
  </Modal>
</template>
