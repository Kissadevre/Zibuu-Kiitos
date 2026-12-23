<script setup lang="ts">
import EmptyState from "../components/EmptyState.vue";
import { defineAsyncComponent } from "vue";
import { useI18n } from "vue-i18n";
import { Plus, Download, Server, Star, Search } from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import type { Host } from "../api";
import UiButton from "../components/UiButton.vue";
import OsIcon from "../components/OsIcon.vue";
const HostDetail = defineAsyncComponent(() => import("../components/HostDetail.vue"));
const emit = defineEmits<{ edit: [Host]; remove: [Host]; create: [] }>(),
  s = useWorkspace(),
  { t } = useI18n();
function drag(e: DragEvent, id: string) {
  e.dataTransfer?.setData("kiitos/host", id);
}
</script>
<template>
  <div class="hosts-layout" :class="{ 'is-empty': !s.hosts.length }">
    <section class="hosts-list">
      <header class="view-header">
        <div>
          <h1>{{ t("hosts.title") }}</h1>
          <p>{{ t("hosts.total", { count: s.filteredHosts.length }) }}</p>
        </div>
        <div v-if="s.hosts.length" class="actions">
          <UiButton :label="t('portable.import')" @click="s.go('portable')"
            >
<Download :size="17" />{{ t("portable.import") }}
</UiButton
          ><UiButton primary :label="t('hosts.new')" @click="emit('create')"
            >
<Plus :size="18" />{{ t("hosts.new") }}
</UiButton
          >
        </div>
      </header>
      <label v-if="s.hosts.length" class="search-field list-search"
        ><Search :size="17" /><input
          v-model="s.search"
          :placeholder="t('hosts.search')"
          :aria-label="t('hosts.search')"
      /></label>
      <div v-if="s.filteredHosts.length" class="table-frame">
        <table class="host-table">
          <thead>
            <tr>
              <th>{{ t("hosts.host") }}</th>
              <th>{{ t("hosts.address") }}</th>
              <th>{{ t("hosts.tags") }}</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="host in s.filteredHosts"
              :key="host.id"
              :class="{ selected: s.selectedHostId === host.id }"
              draggable="true"
              @dragstart="drag($event, host.id)"
            >
              <td>
                <button
                  class="plain host-name"
                  @click="s.selectedHostId = host.id"
                  @dblclick="s.detail(host)"
                >
                  <span class="os-icon" :data-os="host.os_hint?.toLowerCase()"
                    ><OsIcon :hint="host.os_hint" /></span
                  ><span
                    ><strong>{{ host.name }}</strong
                    ><small>{{ host.os_hint || t("app.unknown") }}</small></span
                  ><Star
                    v-if="host.favorite"
                    class="favorite active"
                    :size="13"
                    fill="currentColor"
                  />
                </button>
              </td>
              <td class="mono host-address">{{ host.address }}<small class="muted">{{ host.username||t('hosts.inherited') }}</small></td>
              <td>
                <span
                  v-for="tag in host.tags.slice(0, 2)"
                  :key="tag"
                  class="chip"
                  >{{ tag }}</span
                >
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <EmptyState v-else-if="!s.hosts.length" module="hosts" :title="t('hosts.emptyTitle')" :hint="t('hosts.emptyDescription')">
        <UiButton primary :label="t('hosts.new')" @click="emit('create')" />
        <UiButton :label="t('portable.import')" @click="s.go('portable')" />
      </EmptyState>
      <p v-else class="empty-inline">{{ t('app.noResults') }}</p>
      <p v-if="s.hosts.length" class="list-hint">{{ t("hosts.dragHint") }}</p>
    </section>
    <HostDetail
      v-if="s.selectedHost"
      :host="s.selectedHost"
      @edit="emit('edit', $event)"
      @remove="emit('remove', $event)"
    />
    <aside v-else-if="s.hosts.length" class="host-detail empty-state">
      <Server :size="36" />
      <h2>{{ t("hosts.noSelection") }}</h2>
      <p>{{ t("hosts.noSelectionHint") }}</p>
    </aside>
  </div>
</template>
