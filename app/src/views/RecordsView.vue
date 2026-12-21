<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { Plus, Pencil, Trash2, ShieldCheck, UsersRound } from "lucide-vue-next";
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
          <UsersRound
            v-if="props.kind === 'identities'"
            :size="26"
          /><ShieldCheck v-else :size="26" />{{ t(`modules.${kind}`) }}
        </h1>
      </div>
      <UiButton
        v-if="kind === 'identities'"
        primary
        :label="t('app.create')"
        @click="emit('create')"
        >
<Plus :size="17" />{{ t("app.create") }}
</UiButton
      >
    </header>
    <div class="card table-frame">
      <table v-if="kind === 'identities'">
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
      <table v-else>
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
      <p
        v-if="kind === 'identities' ? !s.identities.length : !s.known.length"
        class="empty-state"
      >
        {{ t("app.empty") }}
      </p>
    </div>
  </section>
</template>
