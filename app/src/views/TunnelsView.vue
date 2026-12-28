<script setup lang="ts">
import { formatNumber } from "../utils/locale";
import EmptyState from "../components/EmptyState.vue";
import { ref,computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  Plus,
  Play,
  Square,
  Pencil,
  Trash2,
  ArrowRight,
} from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import { forwards, type PortForward } from "../api";
import UiButton from "../components/UiButton.vue";
import StatusDot from "../components/StatusDot.vue";
const s = useWorkspace(),
  { t } = useI18n(),
  emit = defineEmits<{
    create: [];
    edit: [PortForward];
    remove: [PortForward];
  }>();
const hostFilter=ref('');
const displayed=computed(()=>s.forwards.filter(f=>!hostFilter.value||f.host_id===hostFilter.value));
async function toggle(f: PortForward) {
  await s.run(async () => {
    if (s.tunnels.some((t) => t.forward_id === f.id)) await forwards.stop(f.id);
    else await forwards.start(f.id);
    s.tunnels = await forwards.status();
  });
}
function status(id: string) {
  return s.tunnels.find((t) => t.forward_id === id);
}
</script>
<template>
  <section class="page-scroll">
    <header class="view-header">
      <div>
        <h1>{{ t("tunnels.title") }}</h1>
        <p>{{ t("tunnels.subtitle") }}</p>
      </div>
      <UiButton v-if="s.forwards.length" primary :label="t('tunnels.new')" @click="emit('create')"
        >
<Plus :size="18" />{{ t("tunnels.new") }}
</UiButton
      >
    </header>
    <label v-if="s.forwards.length" class="field tunnel-filter"><span>{{ t('tunnels.host') }}</span><span class="select-control"><select v-model="hostFilter" :aria-label="t('tunnels.host')"><option value="">{{ t('app.all') }}</option><option v-for="host in s.hosts" :key="host.id" :value="host.id">{{ host.name }}</option></select></span></label>
    <div v-if="displayed.length" class="tunnel-cards">
      <article
        v-for="forward in displayed"
        :key="forward.id"
        class="card tunnel-card"
      >
        <header>
          <h2>
            {{
              s.hosts.find((h) => h.id === forward.host_id)?.name ||
              t("tunnels.host")
            }}
          </h2>
          <StatusDot
            :active="!!status(forward.id)"
            :label="
              t(status(forward.id) ? 'tunnels.active' : 'tunnels.inactive')
            "
          />
        </header>
        <span class="chip">{{ t(`tunnels.${forward.kind}`) }}</span>
        <div class="tunnel-path mono">
          <span>{{ forward.bind_address }}:{{ forward.bind_port }}</span
          ><ArrowRight :size="18" /><span>{{
            forward.kind === "dynamic"
              ? "SOCKS5"
              : `${forward.target_host}:${forward.target_port}`
          }}</span>
        </div>
        <dl class="tunnel-stats">
          <div>
            <dt>{{ t("tunnels.connections") }}</dt>
            <dd>{{ formatNumber(status(forward.id)?.connections || 0) }}</dd>
          </div>
          <div>
            <dt>{{ t("tunnels.traffic") }}</dt>
            <dd class="mono">
              {{ formatNumber(status(forward.id)?.bytes_in || 0) }} B /
              {{ formatNumber(status(forward.id)?.bytes_out || 0) }} B
            </dd>
          </div>
        </dl>
        <p v-if="forward.auto_start" class="muted">
          {{ t("tunnels.autoStart") }}
        </p>
        <div class="actions">
          <UiButton
            :label="t(status(forward.id) ? 'tunnels.stop' : 'tunnels.start')"
            @click="toggle(forward)"
            >
<Square v-if="status(forward.id)" :size="15" /><Play
              v-else
              :size="15"
            />{{
              t(status(forward.id) ? "tunnels.stop" : "tunnels.start")
            }}
</UiButton
          ><UiButton
            :label="t('app.edit')"
            :disabled="!!status(forward.id)"
            @click="emit('edit', forward)"
            >
<Pencil :size="14" />{{ t("app.edit") }}
</UiButton
          ><UiButton
            :label="t('app.delete')"
            danger
            :disabled="!!status(forward.id)"
            :title="status(forward.id) ? t('tunnels.deleteActive') : undefined"
            @click="emit('remove', forward)"
            >
<Trash2 :size="14"
          />
</UiButton>
        </div>
      </article>
    </div>
    <EmptyState v-else-if="!s.forwards.length" module="tunnels" :title="t('tunnels.empty')">
      <UiButton primary :label="t('tunnels.new')" @click="emit('create')" />
    </EmptyState>
    <p v-else class="empty-inline">{{ t('app.noResults') }}</p>
  </section>
</template>
