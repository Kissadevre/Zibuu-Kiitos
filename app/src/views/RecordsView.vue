<script setup lang="ts">
import EmptyState from "../components/EmptyState.vue";
import { useI18n } from "vue-i18n";
import { Plus, Pencil, Trash2 } from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import type { Identity, KnownHost } from "../api";
import UiButton from "../components/UiButton.vue";
const props = defineProps<{ kind: "identities" | "known" }>(),
  emit = defineEmits<{
    create: [];
    edit: [Identity];
    remove: [Identity | KnownHost];
  }>(),
  s = useWorkspace(),
  { t } = useI18n();
</script>
<template>
  <section class="page-scroll">
    <header class="view-header">
      <div>
        <h1>
          {{ t(`modules.${props.kind}`) }}
        </h1>
      </div>
      <UiButton
        v-if="kind === 'identities' && s.identities.length"
        primary
        :label="t('app.create')"
        @click="emit('create')"
        >
<Plus :size="17" />{{ t("app.create") }}
</UiButton
      >
    </header>
    <EmptyState v-if="kind === 'identities' ? !s.identities.length : !s.known.length" :module="kind" :title="t(`modules.${kind}`)" :hint="t(kind === 'identities' ? 'hosts.emptyIdentities' : 'hosts.emptyKnown')">
      <UiButton v-if="kind === 'identities'" primary :label="t('app.create')" @click="emit('create')" />
      <UiButton v-else :label="t('modules.portable')" @click="s.go('portable')" />
    </EmptyState>
    <div v-else class="table-frame">
      <table v-if="kind === 'identities' && s.identities.length">
        <thead>
          <tr>
            <th>{{ t("app.name") }}</th>
            <th>{{ t("hosts.username") }}</th>
            <th>{{ t("hosts.auth") }}</th>
            <th>{{ t("app.actions") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="identity in s.identities" :key="identity.id">
            <td>{{ identity.name }}</td>
            <td>{{ identity.username }}</td>
            <td>{{ t(`hosts.${identity.auth_method}Method`) }}</td>
            <td>
              <div class="actions">
                <UiButton :label="t('app.edit')" @click="emit('edit', identity)"
                  >
<Pencil :size="14" />
</UiButton
                ><UiButton
                  :label="t('app.delete')"
                  danger
                  @click="emit('remove', identity)"
                  >
<Trash2 :size="14"
                />
</UiButton>
              </div>
            </td>
          </tr>
        </tbody>
      </table>
      <table v-else-if="kind === 'known' && s.known.length">
        <thead>
          <tr>
            <th>{{ t("hosts.host") }}</th>
            <th>{{ t("keys.algorithm") }}</th>
            <th>{{ t("keys.fingerprint") }}</th>
            <th>{{ t("app.actions") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="host in s.known" :key="host.id">
            <td>{{ host.host_pattern }}</td>
            <td>{{ host.key_type }}</td>
            <td class="mono">{{ host.fingerprint_sha256 }}</td>
            <td>
              <UiButton
                :label="t('app.delete')"
                danger
                @click="emit('remove', host)"
                >
<Trash2 :size="14"
              />
</UiButton>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
