<script setup lang="ts">
import { ref, watch, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { zabbix } from '../api';
import type { ServerProblems, ZabbixServer, ZHost, ZabbixLink } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { useOperations } from '../stores/operations';
import SeverityBadge from './SeverityBadge.vue';
import CheckState from './CheckState.vue';
import Modal from './Modal.vue';
import UiButton from './UiButton.vue';
const props = defineProps<{
    hostId: string;
}>(), s = useWorkspace(), o = useOperations(), { t } = useI18n(), problems = ref<ServerProblems[]>([]), servers = ref<ZabbixServer[]>([]), hosts = ref<ZHost[]>([]), links = ref<ZabbixLink[]>([]), linking = ref(false), server = ref(''), target = ref(''), busy = ref(false);
const hostMonitors = computed(() => o.monitors.filter(m => m.monitor.host_id === props.hostId));
let request = 0;
async function load() { if (!s.vault.unlocked || !s.isEnabled('zabbix'))
    return; const ticket = ++request; await s.run(async () => { const data = await Promise.all([zabbix.hostProblems(props.hostId), zabbix.servers(), zabbix.links()]); if (ticket === request && s.vault.unlocked && s.isEnabled('zabbix'))
    [problems.value, servers.value, links.value] = data; }); }
async function loadHosts() { hosts.value = []; target.value = ''; if (!server.value || !s.isEnabled('zabbix'))
    return; const id = server.value; await s.run(async () => { const result = await zabbix.hosts(id); if (server.value === id && s.isEnabled('zabbix')) {
    hosts.value = result;
    target.value = links.value.find(l => l.host_id === props.hostId && l.zabbix_server_id === id)?.zabbix_hostid || '';
} }); }
function open() { server.value = servers.value[0]?.id || ''; linking.value = true; void loadHosts(); }
async function save() { busy.value = true; await s.run(async () => { await zabbix.setLink(props.hostId, server.value, target.value || null); linking.value = false; await load(); }); busy.value = false; }
watch(() => [props.hostId, s.isEnabled('zabbix')], () => {
    request++; problems.value = []; servers.value = []; links.value = []; hosts.value = []; linking.value = false;
    void load();
}, { immediate: true });
watch(server, loadHosts);
watch(() => o.problems, load, { deep: true });
</script>
<template>
  <section v-if="s.isEnabled('monitoring')" class="detail-section">
    <h3>{{ t('modules.monitoring') }}</h3>
    <div v-for="monitor in hostMonitors" :key="monitor.monitor.id" class="entity-row">
      <button class="plain text-link" @click="s.go('monitoring')">{{ monitor.monitor.name }}</button>
      <CheckState :status="monitor.status" />
    </div>
    <p v-if="!hostMonitors.length" class="muted">{{ t('hosts.notMonitored') }}</p>
  </section>
  <section v-if="s.isEnabled('zabbix')" class="detail-section host-zabbix">
    <header class="section-heading">
      <h3>{{ t('modules.zabbix') }}</h3>
      <UiButton :label="t('zabbix.link')" :disabled="!servers.length" @click="open" />
    </header>
    <div v-for="serverProblems in problems" :key="serverProblems.server_id">
      <small class="muted">{{ serverProblems.server_name }}</small>
      <p v-if="!serverProblems.ok" class="danger-text">{{ serverProblems.error }}</p>
      <div v-for="problem in serverProblems.problems" :key="problem.eventid" class="host-problem">
        <SeverityBadge :severity="problem.severity" />
        <span>{{ problem.name }}</span>
      </div>
    </div>
    <p v-if="!problems.some(p=>p.problems.length)" class="muted">{{ t('zabbix.noProblems') }}</p>
  </section>
  <Modal v-if="linking" :title="t('zabbix.link')" @close="linking=false">
    <form id="link-form" class="stack" @submit.prevent="save">
      <label class="field">
        <span>{{ t('zabbix.server') }}</span>
        <span class="select-control"><select :aria-label="t('zabbix.server')" v-model="server" required>
          <option v-for="item in servers" :key="item.id" :value="item.id">{{ item.name }}</option>
        </select></span>
      </label>
      <label class="field">
        <span>{{ t('zabbix.host') }}</span>
        <span class="select-control"><select :aria-label="t('zabbix.host')" v-model="target">
          <option value="">{{ t('zabbix.unlink') }}</option>
          <option v-for="host in hosts" :key="host.hostid" :value="host.hostid">{{ host.name||host.host }}</option>
        </select></span>
      </label>
    </form>
    <template #footer>
      <UiButton :label="t('app.cancel')" @click="linking=false" />
      <UiButton primary :label="t('app.save')" :loading="busy" type="submit" form="link-form" />
    </template>
  </Modal>
</template>
