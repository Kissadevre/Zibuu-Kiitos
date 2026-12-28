<script setup lang="ts">
import { formatPercentage } from "../utils/locale";
import { ref, computed, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Upload, Download, ArrowLeftRight, Pause } from 'lucide-vue-next';
import { sftp } from '../api';
import type { TransferLog } from '../bindings';
import { useWorkspace } from '../stores/workspace';
import { useOperations } from '../stores/operations';
import { formatBytes, formatDate } from '../utils/operations';
import SftpPane from '../components/SftpPane.vue';
import CheckState from '../components/CheckState.vue';
import UiButton from '../components/UiButton.vue';
const s = useWorkspace(), o = useOperations(), { t } = useI18n(), left = ref<InstanceType<typeof SftpPane>>(), right = ref<InstanceType<typeof SftpPane>>(), tab = ref('queue'), paused = ref(false), history = ref<TransferLog[]>([]), busy = ref(false);
const queue = computed(() => Object.values(o.transfers));
async function transfer(source: {
    endpoint: string;
    paths: string[];
}, destination: {
    endpoint: string;
    path: string;
}) {
    if (!source.paths.length || busy.value)
        return;
    busy.value = true;
    try {
        await sftp.transfer(source.endpoint, source.paths, destination.endpoint, destination.path, 'ask');
        await o.refresh();
    }
    catch (e) {
        s.error(e);
    }
    finally {
        busy.value = false;
    }
}
function copy(source: typeof left.value, dest: typeof left.value) { if (source && dest)
    void transfer({ endpoint: source.endpoint, paths: source.selected }, { endpoint: dest.endpoint, path: dest.path }); }
async function hidden(value: boolean) { if (s.settings)
    await s.run(() => s.saveSettings({ ...s.settings!, sftp_show_hidden: value })); }
async function pauseAll() { await s.run(async () => { await sftp.pauseAll(!paused.value); paused.value = !paused.value; }); }
watch(tab, async (value) => { if (value === 'history')
    await s.run(async () => { history.value = await sftp.history(100); }); });
watch(() => queue.value.filter(t => t.state === 'done').length, () => { void left.value?.reload(); void right.value?.reload(); });
</script>
<template>
  <section class="page-scroll sftp-view">
    <header class="view-header">
      <div>
        <h1>
          {{ t('modules.sftp') }}
        </h1>
        <p>{{ t('sftp.subtitle') }}</p>
      </div>
      <div class="actions">
      <label class="check">
        <input type="checkbox" :checked="s.settings?.sftp_show_hidden" @change="hidden(($event.target as HTMLInputElement).checked)" />
        {{ t('sftp.hidden') }}
      </label>
        <UiButton primary :label="t('sftp.upload')" :disabled="!left?.selected.length || busy" @click="copy(left,right)">
          <Upload :size="17" />
          {{ t('sftp.upload') }}
        </UiButton>
        <UiButton :label="t('sftp.download')" :disabled="!right?.selected.length || busy" @click="copy(right,left)">
          <Download :size="17" />
          {{ t('sftp.download') }}
        </UiButton>
      </div>
    </header>
    <div v-if="left?.endpoint!=='local' && right?.endpoint!=='local'" class="sftp-options">
      <span v-if="left?.endpoint!=='local'&&right?.endpoint!=='local'" class="muted flex-line">
        <ArrowLeftRight :size="16" />
        {{ t('sftp.remoteRelay') }}
      </span>
    </div>
    <div class="sftp-panes">
      <SftpPane ref="left" initial="local" :label="t('sftp.left')" :hidden="!!s.settings?.sftp_show_hidden" @transfer="transfer" />
      <SftpPane ref="right" :initial="s.selectedHostId || 'local'" :label="t('sftp.right')" :hidden="!!s.settings?.sftp_show_hidden" @transfer="transfer" />
    </div>
    <section class="card transfer-queue">
      <header class="section-heading">
        <div class="segmented" role="tablist" :aria-label="t('sftp.transfers')">
          <button v-for="value in ['queue','history']" :key="value" role="tab" :aria-selected="tab===value" :class="{selected:tab===value}" @click="tab=value">
            {{ t(`sftp.${value}`) }}
            <span v-if="value==='queue'" class="count">{{ o.activeTransfers }}</span>
          </button>
        </div>
        <UiButton v-if="tab==='queue'" :label="t(paused?'sftp.resumeAll':'sftp.pauseAll')" @click="pauseAll">
          <Pause :size="16" />
          {{ t(paused?'sftp.resumeAll':'sftp.pauseAll') }}
        </UiButton>
      </header>
      <div class="table-frame">
        <table v-if="tab==='queue'">
          <thead>
            <tr>
              <th>{{ t('sftp.name') }}</th>
              <th>{{ t('sftp.route') }}</th>
              <th>{{ t('sftp.progress') }}</th>
              <th>{{ t('sftp.speed') }}</th>
              <th>{{ t('sftp.eta') }}</th>
              <th>{{ t('app.actions') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in queue" :key="item.id">
              <td>
                <strong>{{ item.name }}</strong>
                <CheckState :status="item.state" />
              </td>
              <td>
                <small class="mono break">{{ item.source }} → {{ item.destination }}</small>
                <p v-if="item.error" class="danger-text">{{ item.error }}</p>
              </td>
              <td class="transfer-progress">
                <progress :value="item.bytes_done" :max="item.bytes_total||1" :aria-label="`${t('sftp.progress')} ${item.name}`" />
                <small>{{ formatPercentage(Math.round(item.bytes_done/(item.bytes_total||1)*100)) }} · {{ formatBytes(item.bytes_done) }} / {{ formatBytes(item.bytes_total) }}</small>
              </td>
              <td>{{ item.state==='running'?formatBytes(item.speed_bps)+'/s':'—' }}</td>
              <td>{{ item.state==='running'&&item.speed_bps?Math.ceil((item.bytes_total-item.bytes_done)/item.speed_bps)+' s':'—' }}</td>
              <td>
                <div v-if="['running','paused','queued'].includes(item.state)" class="actions">
                  <UiButton :label="t(item.state==='paused'?'sftp.resume':'sftp.pause')" @click="s.run(()=>sftp.pause(item.id,item.state!=='paused'))" />
                  <UiButton :label="t('app.cancel')" @click="s.run(()=>sftp.cancel(item.id))" />
                </div>
              </td>
            </tr>
          </tbody>
        </table>
        <table v-else>
          <thead>
            <tr>
              <th>{{ t('sftp.route') }}</th>
              <th>{{ t('sftp.size') }}</th>
              <th>{{ t('sftp.mtime') }}</th>
              <th>{{ t('sftp.state') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in history" :key="item.id">
              <td class="mono">{{ item.source }} → {{ item.destination }}</td>
              <td>{{ formatBytes(item.bytes) }}</td>
              <td>{{ formatDate(item.started_at) }}</td>
              <td>
                <CheckState :status="item.status" />
                <p v-if="item.error" class="danger-text">{{ item.error }}</p>
              </td>
            </tr>
          </tbody>
        </table>
        <p v-if="!(tab==='queue'?queue.length:history.length)" class="empty-inline">{{ t('sftp.emptyQueue') }}</p>
      </div>
    </section>
  </section>
</template>
