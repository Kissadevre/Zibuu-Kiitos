<script setup lang="ts">
import { computed } from "vue";
import { connectionSummary } from "../utils/hosts";
import { useI18n } from "vue-i18n";
import {
  Server,
  Star,
  Terminal,
  Pencil,
  Copy,
  Trash2,
  Cable,
  ShieldCheck,
  Network,
  UserRound,
  Folder,
  KeyRound,
} from "lucide-vue-next";
import type { Host } from "../api";
import { hosts } from "../api";
import { useWorkspace } from "../stores/workspace";
import HostServerStats from "./HostServerStats.vue";
import HostZabbix from "./HostZabbix.vue";
import UiButton from "./UiButton.vue";
import StatusDot from "./StatusDot.vue";
const props = defineProps<{ host: Host }>(),
  emit = defineEmits<{ edit: [Host]; remove: [Host] }>(),
  s = useWorkspace(),
  { t } = useI18n();
const summary=computed(()=>connectionSummary(props.host,s.groups,s.identities));
async function favorite() {
  await s.run(async () => {
    await hosts.setFavorite(props.host.id, !props.host.favorite);
    await s.refresh();
  });
}
async function duplicate() {
  await s.run(async () => {
    const h = await hosts.duplicate(props.host.id);
    await s.refresh();
    s.selectedHostId = h.id;
  });
}
async function test() {
  await s.run(async () =>
    s.notify(t("hosts.testResult"), await hosts.testConnection(props.host.id)),
  );
}
</script>
<template>
  <aside class="host-detail">
    <div class="detail-heading">
      <div class="host-avatar"><Server :size="25" /></div>
      <h2>{{ host.name }}</h2>
      <button
        class="plain favorite"
        :class="{ active: host.favorite }"
        :aria-label="t('hosts.favorite')"
        :aria-pressed="host.favorite"
        @click="favorite"
      >
        <Star :size="23" :fill="host.favorite ? 'currentColor' : 'none'" />
      </button>
    </div>
    <StatusDot :label="t('app.unknown')" />
    <dl class="connection-summary">
      <div>
        <dt><Network :size="16" />{{ t("hosts.address") }}</dt>
        <dd class="mono">{{ host.address }}</dd>
      </div>
      <div>
        <dt><Cable :size="16" />{{ t("hosts.port") }}</dt>
        <dd>
          {{ summary.port }}
        </dd>
      </div>
      <div>
        <dt><UserRound :size="16" />{{ t("hosts.username") }}</dt>
        <dd>
          {{ summary.username }}
        </dd>
      </div>
      <div>
        <dt><KeyRound :size="16" />{{ t("hosts.auth") }}</dt>
        <dd>{{ t(`hosts.${summary.auth}Method`) }}</dd>
      </div>
      <div>
        <dt><Folder :size="16" />{{ t("hosts.group") }}</dt>
        <dd>
          {{
            summary.groupPath || t("app.none")
          }}
        </dd>
      </div>
    </dl>
    <UiButton
      primary
      class="w-full"
      :label="t('hosts.terminal')"
      @click="s.connect(host.id)"
      >
<Terminal :size="17" />{{ t("hosts.terminal") }}
</UiButton
    >
    <div class="detail-actions">
      <UiButton :label="t('app.edit')" :aria-label="t('app.edit')" @click="emit('edit', host)"
        >
<Pencil :size="15" />{{ t("app.edit") }}
</UiButton
      ><UiButton :label="t('hosts.test')" :aria-label="t('hosts.test')" @click="test"
        >
<ShieldCheck :size="15" />{{ t("hosts.testShort") }}
</UiButton
      ><UiButton iconOnly :label="t('hosts.duplicate')" :aria-label="t('hosts.duplicate')" @click="duplicate"
        >
<Copy :size="15" />
</UiButton
      ><UiButton iconOnly :label="t('app.delete')" :aria-label="t('app.delete')" danger @click="emit('remove', host)"
        >
<Trash2 :size="15" />
</UiButton
      >
    </div>
    <div class="detail-section section-heading">
      <h3><Cable :size="16" />{{ t("tunnels.title") }}</h3>
      <button class="plain text-link" @click="s.go('tunnels')">
        {{ t('tunnels.count', { count: s.forwards.filter(f => f.host_id === host.id).length }) }} · {{ t('app.open') }}
      </button>
    </div>
    <div v-if="host.tags.length" class="detail-section">
      <h3>{{ t("hosts.tags") }}</h3>
      <div class="chips">
        <span v-for="tag in host.tags" :key="tag" class="chip">{{ tag }}</span>
      </div>
    </div>
    <HostServerStats v-if="s.isEnabled('system')" :host-id="host.id" />
    <HostZabbix :host-id="host.id" />
    <p v-if="host.notes" class="notes">{{ host.notes }}</p>
    <p class="detail-hint">
      <ShieldCheck :size="16" />{{ t("hosts.connectionHint") }}
    </p>
  </aside>
</template>
