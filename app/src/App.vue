<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref, watch, defineAsyncComponent } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter, useRoute } from "vue-router";
import {
  Server,
  KeyRound,
  Folder,
  Activity,
  Workflow,
  Settings,
  Search,
  Plus,
  Star,
  Tag,
  LockKeyhole,
  Terminal,
  Cable,
  Info,
  PanelLeftClose,
  PanelLeftOpen,
  X,
  ShieldCheck,
  UsersRound,
} from "lucide-vue-next";
import { applyAppearance } from "./theme/tokens";
import { useWorkspace, type Module } from "./stores/workspace";
import * as api from "./api";
import type { Host, Group, Identity, PortForward } from "./api";
import VaultScreen from "./views/VaultScreen.vue";
import HostsView from "./views/HostsView.vue";
const KeysView=defineAsyncComponent(()=>import("./views/KeysView.vue"));
const SettingsView=defineAsyncComponent(()=>import("./views/SettingsView.vue"));
const PortableView=defineAsyncComponent(()=>import("./views/PortableView.vue"));
const TunnelsView=defineAsyncComponent(()=>import("./views/TunnelsView.vue"));
const TerminalView=defineAsyncComponent(()=>import("./views/TerminalView.vue"));
const RecordsView=defineAsyncComponent(()=>import("./views/RecordsView.vue"));
import HostDetail from "./components/HostDetail.vue";
import GroupBranch from "./components/GroupBranch.vue";
import EntityEditor from "./components/EntityEditor.vue";
import PromptDialog from "./components/PromptDialog.vue";
import CommandPalette from "./components/CommandPalette.vue";
import UiButton from "./components/UiButton.vue";
import Modal from "./components/Modal.vue";
const s = useWorkspace(),
  { t } = useI18n(),
  router = useRouter(),
  route = useRoute();
const rail = [
  { key: "hosts", icon: Server },
  { key: "keys", icon: KeyRound },
  { key: "sftp", icon: Folder },
  { key: "monitoring", icon: Activity },
  { key: "zabbix", icon: null },
  { key: "automations", icon: Workflow },
] as const;
const collapsed = ref(false),
  sidebarWidth = ref(244),
  palette = ref(false),
  onboardingImport = ref(false),
  dragTab = ref("");
const editor = ref<{
  kind: "host" | "group" | "identity" | "forward";
  item?: Host | Group | Identity | PortForward;
  hostId?: string;
}>();
const confirm = ref<{
    name: string;
    kind: "host" | "group" | "identity" | "forward" | "known";
    id: string;
  }>(),
  deleteMode = ref<api.GroupDeleteMode>("move_to_parent"),
  deleting = ref(false);
const open = computed(
  () => s.ready && s.vault.unlocked && !!s.settings?.onboarding_done,
);
const allTags = computed(() =>
  [...new Set(s.hosts.flatMap((h) => h.tags))].sort(),
);
const terminalActive = computed(() => s.activeTab?.kind === "terminal");
const activeHost = computed(() =>
  s.hosts.find((h) => h.id === s.activeTab?.hostId),
);
let lastTouch = 0,
  poll: ReturnType<typeof setInterval> | undefined;
function edit(
  kind: NonNullable<typeof editor.value>["kind"],
  item?: Host | Group | Identity | PortForward,
) {
  editor.value = { kind, item };
}
function remove(
  kind: NonNullable<typeof confirm.value>["kind"],
  item: { id: string; name?: string; host_pattern?: string },
) {
  confirm.value = {
    kind,
    id: item.id,
    name: item.name || item.host_pattern || `${t("tunnels.title")} ${item.id}`,
  };
  deleteMode.value = "move_to_parent";
}
async function deleteItem() {
  if (!confirm.value) return;
  deleting.value = true;
  const { kind, id } = confirm.value;
  await s.run(async () => {
    if (kind === "host") await api.hosts.remove(id);
    if (kind === "group") await api.groups.remove(id, deleteMode.value);
    if (kind === "identity") await api.identities.remove(id);
    if (kind === "forward") await api.forwards.remove(id);
    if (kind === "known") await api.knownHosts.remove(id);
    await s.refresh();
    confirm.value = undefined;
  });
  deleting.value = false;
}
function go(module: Module) {
  s.go(module);
  void router.replace(`/${module}`);
}
function activity() {
  if (s.vault.unlocked && Date.now() - lastTouch > 30000) {
    lastTouch = Date.now();
    void s.run(() => api.vault.touch());
  }
}
function key(e: KeyboardEvent) {
  activity();
  if (open.value && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    palette.value = !palette.value;
  }
}
function resize(e: MouseEvent) {
  const start = e.clientX,
    width = sidebarWidth.value;
  const move = (ev: MouseEvent) =>
    (sidebarWidth.value = Math.max(
      190,
      Math.min(360, width + ev.clientX - start),
    ));
  const stop = () => {
    window.removeEventListener("mousemove", move);
    window.removeEventListener("mouseup", stop);
  };
  window.addEventListener("mousemove", move);
  window.addEventListener("mouseup", stop, { once: true });
}
const systemTheme=matchMedia('(prefers-color-scheme: dark)');
function updateSystemTheme(){if(s.settings?.theme==='system')applyAppearance('system',s.settings.density)}
function groupReset() {
  s.groupFilter = null;
  s.tagFilter = "";
  s.favorites = false;
}
watch(
  () => s.vault.unlocked,
  (value) => {
    if (!value) {
      editor.value = undefined;
      confirm.value = undefined;
      palette.value = false;
      onboardingImport.value = false;
    }
  },
);
watch(
  () => route.params.module,
  (value) => {
    if (
      open.value &&
      typeof value === "string" &&
      [
        "hosts",
        "keys",
        "sftp",
        "monitoring",
        "zabbix",
        "automations",
        "settings",
        "tunnels",
        "identities",
        "known",
        "portable",
      ].includes(value)
    )
      s.go(value as Module);
  },
);
onMounted(async () => {
  window.addEventListener("keydown", key);
  systemTheme.addEventListener("change",updateSystemTheme);
  window.addEventListener("mousemove", activity);
  await s.initialize();
  const initial = route.params.module;
  if (
    open.value &&
    typeof initial === "string" &&
    ["keys", "settings", "tunnels", "portable", "identities", "known"].includes(
      initial,
    )
  )
    s.go(initial as Module);
  poll = setInterval(() => {
    if (s.vault.unlocked)
      void s.run(async () => (s.tunnels = await api.forwards.status()));
  }, 3000);
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", key);
  systemTheme.removeEventListener("change",updateSystemTheme);
  window.removeEventListener("mousemove", activity);
  clearInterval(poll);
});
</script>
<template>
  <div v-if="!s.ready" class="loading-screen" role="status">
    <span class="brand-mark">K</span>
    <p>{{ t("app.loading") }}</p>
  </div>
  <div
    v-show="open"
    class="app-shell"
    :inert="!open"
    :aria-hidden="!open"
    :style="{ '--sidebar-width': collapsed ? '0px' : `${sidebarWidth}px` }"
  >
    <nav class="module-rail" :aria-label="t('app.brand')">
      <div class="rail-brand" aria-hidden="true">K</div>
      <button
        v-for="item in rail"
        :key="item.key"
        :class="{ active: s.module === item.key }"
        :aria-label="t(`modules.${item.key}`)"
        :aria-current="s.module === item.key ? 'page' : undefined"
        :title="t(`modules.${item.key}`)"
        @click="go(item.key)"
      >
        <component :is="item.icon" v-if="item.icon" :size="22" /><span
          v-else
          class="zabbix-icon"
          >Z</span
        ><span>{{ t(`modules.${item.key}`) }}</span>
</button
      ><button
        class="rail-settings"
        :class="{ active: s.module === 'settings' }"
        :aria-label="t('modules.settings')"
        @click="go('settings')"
      >
        <Settings :size="22" /><span>{{ t("modules.settings") }}</span>
      </button>
    </nav>
    <aside v-show="!collapsed" class="context-sidebar">
      <header>
        <h2>
          {{ t(terminalActive ? "terminal.title" : `modules.${s.module}`) }}
        </h2>
        <button
          class="plain"
          :aria-label="t('app.collapse')"
          @click="collapsed = true"
        >
          <PanelLeftClose :size="17" />
        </button>
      </header>
      <template v-if="s.module === 'hosts' && !terminalActive"
        >
<label class="search-field"
          ><Search :size="17" /><input
            v-model="s.search"
            :placeholder="t('hosts.search')"
            :aria-label="t('hosts.search')" /></label
        ><button
          class="sidebar-item"
          :class="{ selected: !s.groupFilter && !s.favorites && !s.tagFilter }"
          @click="groupReset"
        >
          <Server :size="17" /><span>{{ t("hosts.all") }}</span
          ><span class="count">{{ s.hosts.length }}</span>
        </button>
        <div class="sidebar-section-title">
          <span>{{ t("hosts.groups") }}</span
          ><button
            class="plain"
            :aria-label="t('hosts.newGroup')"
            @click="edit('group')"
          >
            <Plus :size="16" />
          </button>
        </div>
        <GroupBranch
          v-for="group in s.groups.filter((g) => !g.parent_id)"
          :key="group.id"
          :group="group"
          @edit="edit('group', $event)"
        /><button
          class="sidebar-item"
          :class="{ selected: s.favorites }"
          @click="
            s.favorites = !s.favorites;
            s.groupFilter = null;
          "
        >
          <Star class="favorite active" :size="17" /><span>{{
            t("hosts.favorites")
          }}</span
          ><span class="count">{{
            s.hosts.filter((h) => h.favorite).length
          }}</span>
        </button>
        <div class="sidebar-section-title">
          <span>{{ t("hosts.tags") }}</span>
        </div>
        <button
          v-for="tag in allTags"
          :key="tag"
          class="sidebar-item"
          :class="{ selected: s.tagFilter === tag }"
          @click="s.tagFilter = s.tagFilter === tag ? '' : tag"
        >
          <Tag :size="16" /><span>{{ tag }}</span
          ><span class="count">{{
            s.hosts.filter((h) => h.tags.includes(tag)).length
          }}</span>
        </button>
</template
      ><template v-else-if="terminalActive"
        >
<div class="sidebar-section-title">
          {{ t("terminal.sessions", { count: s.sessionCount }) }}
        </div>
        <template
          v-for="tab in s.tabs.filter((t) => t.kind === 'terminal')"
          :key="tab.id"
          >
<button
            v-for="pane in tab.panes"
            :key="pane.id"
            class="sidebar-item"
            :class="{ selected: tab.id === s.activeId }"
            @click="s.activate(tab.id)"
          >
            <Terminal :size="16" /><span>{{ pane.title }}</span
            ><span
              v-if="pane.sessionId"
              class="session-dot"
            />
</button>
</template
        ><button class="sidebar-item" @click="s.connect(null)">
          <Plus :size="17" />{{ t("app.local") }}
        </button>
</template
      ><template v-else-if="s.module === 'keys'"
        >
<button class="sidebar-item selected">
          <KeyRound :size="17" />{{ t("keys.all")
          }}<span class="count">{{ s.keys.length }}</span>
        </button>
        <div class="sidebar-note">
          <ShieldCheck :size="25" />
          <p>{{ t("app.protected") }}</p>
        </div>
</template
      ><template v-else-if="s.module === 'settings'"
        >
<button
          v-for="item in [
            'settings',
            'portable',
            'identities',
            'known',
          ] as Module[]"
          :key="item"
          class="sidebar-item"
          @click="go(item)"
        >
          <Settings :size="16" />{{ t(`modules.${item}`) }}
        </button>
</template
      ><template v-else
        >
<div class="sidebar-note">
          <component
            :is="s.module === 'tunnels' ? Cable : ShieldCheck"
            :size="28"
          />
          <p>{{ t(`modules.${s.module}`) }}</p>
        </div>
</template
      >
      <div class="sidebar-bottom">
        <button class="sidebar-item" @click="palette = true">
          <Search :size="16" /><span>{{ t("app.search") }}</span
          ><kbd>⌘ K</kbd>
</button
        ><button class="sidebar-item" @click="go('tunnels')">
          <Cable :size="16" />{{ t("tunnels.title")
          }}<span class="count">{{ s.tunnels.length }}</span>
</button
        ><button class="sidebar-item" @click="go('identities')">
          <UsersRound :size="16" />{{ t("modules.identities") }}
</button
        ><button class="sidebar-item" @click="go('known')">
          <ShieldCheck :size="16" />{{ t("modules.known") }}
        </button>
      </div>
      <div
        class="sidebar-resize"
        role="separator"
        tabindex="0"
        aria-orientation="vertical"
        :aria-label="t('app.resize')"
        :aria-valuenow="sidebarWidth"
        aria-valuemin="190"
        aria-valuemax="360"
        @mousedown.prevent="resize"
        @keydown.left.prevent="sidebarWidth = Math.max(190, sidebarWidth - 10)"
        @keydown.right.prevent="sidebarWidth = Math.min(360, sidebarWidth + 10)"
      />
    </aside>
    <section class="workspace">
      <div class="workspace-tabs" role="tablist" :aria-label="t('app.brand')">
        <button
          v-if="collapsed"
          class="plain expand-sidebar"
          :aria-label="t('app.expand')"
          @click="collapsed = false"
        >
          <PanelLeftOpen :size="19" />
        </button>
        <div
          v-for="tab in s.tabs"
          :key="tab.id"
          class="workspace-tab"
          :class="{ selected: tab.id === s.activeId }"
          draggable="true"
          @dragstart="dragTab = tab.id"
          @dragover.prevent
          @drop.prevent="s.reorder(dragTab, tab.id)"
        >
          <button
            role="tab"
            :aria-selected="tab.id === s.activeId"
            :aria-controls="`workspace-${tab.id}`"
            @click="s.activate(tab.id)"
          >
            <Terminal v-if="tab.kind === 'terminal'" :size="16" /><KeyRound
              v-else-if="tab.kind === 'keys'"
              :size="16"
            /><Settings v-else-if="tab.kind === 'settings'" :size="16" /><Server
              v-else
              :size="16"
            /><span>{{ tab.title }}</span>
</button
          ><button
            class="plain close-tab"
            :aria-label="t('app.closeTab', { name: tab.title })"
            @click="s.closeTab(tab.id)"
          >
            <X :size="14" />
          </button>
        </div>
        <button
          class="plain new-tab"
          :aria-label="t('app.local')"
          @click="s.connect(null)"
        >
          <Plus :size="21" />
        </button>
      </div>
      <main class="workspace-content">
        <template v-for="tab in s.tabs" :key="tab.id"
          >
<div
            v-if="tab.kind === 'terminal'"
            :id="`workspace-${tab.id}`"
            v-show="tab.id === s.activeId"
            class="tab-panel"
            role="tabpanel"
          >
            <TerminalView :tab="tab" />
</div
        >
</template>
        <div
          v-if="s.activeTab?.kind !== 'terminal'"
          :id="`workspace-${s.activeId}`"
          class="tab-panel"
          role="tabpanel"
        >
          <HostsView
            v-if="s.activeTab?.kind === 'hosts'"
            @create="edit('host')"
            @edit="edit('host', $event)"
            @remove="remove('host', $event)"
          /><KeysView
            v-else-if="s.activeTab?.kind === 'keys' && open"
          /><SettingsView
            v-else-if="s.activeTab?.kind === 'settings' && open"
          /><PortableView
            v-else-if="s.activeTab?.kind === 'portable' && open"
          /><TunnelsView
            v-else-if="s.activeTab?.kind === 'tunnels'"
            @create="edit('forward')"
            @edit="edit('forward', $event)"
            @remove="remove('forward', $event)"
          /><RecordsView
            v-else-if="s.activeTab?.kind === 'identities'"
            kind="identities"
            @create="edit('identity')"
            @edit="edit('identity', $event)"
            @remove="remove('identity', $event)"
          /><RecordsView
            v-else-if="s.activeTab?.kind === 'known'"
            kind="known"
            @remove="remove('known', $event)"
          /><HostDetail
            v-else-if="s.activeTab?.kind === 'detail' && activeHost"
            :host="activeHost"
            @edit="edit('host', $event)"
            @remove="remove('host', $event)"
          />
          <section v-else class="empty-state placeholder-view">
            <Workflow v-if="s.module === 'automations'" :size="42" /><Folder
              v-else-if="s.module === 'sftp'"
              :size="42"
            /><Activity v-else :size="42" /><span class="chip">{{
              t(`modules.${s.module}`)
            }}</span>
            <h1>{{ t("app.soon") }}</h1>
            <p>{{ t("app.soonDescription") }}</p>
          </section>
        </div>
      </main>
    </section>
    <footer class="status-bar">
      <button :aria-label="t('vault.lock')" @click="s.run(() => s.lock())">
        <LockKeyhole class="success-text" :size="16" />{{
          t("vault.opened")
        }}
</button
      ><span
        ><Terminal :size="15" />{{
          t("terminal.sessions", { count: s.sessionCount })
        }}</span
      ><button @click="go('tunnels')">
        <Cable :size="15" />{{
          t("tunnels.activeCount", { count: s.tunnels.length })
        }}
</button
      ><span class="status-version"
        ><Info :size="15" />{{ s.info?.version }}</span
      >
    </footer>
  </div>
  <VaultScreen
    v-if="s.ready && !open"
    @import="onboardingImport = true"
  /><template v-if="s.vault.unlocked"
    >
<EntityEditor
      v-if="editor"
      :kind="editor.kind"
      :item="editor.item"
      :hostId="editor.hostId"
      @close="editor = undefined"
      @remove="editor?.item && remove('group', editor.item); editor=undefined" /><CommandPalette
      v-if="palette && open"
      @close="palette = false" /><PromptDialog /><Modal
      v-if="confirm"
      :title="t('app.deleteNamed', { name: confirm.name })"
      @close="confirm = undefined"
      >
<p>{{ t("app.deleteWarning") }}</p>
      <label v-if="confirm.kind === 'group'" class="field"
        ><span>{{ t("hosts.deleteMode") }}</span
        ><select v-model="deleteMode">
          <option value="move_to_parent">{{ t("hosts.moveParent") }}</option>
          <option value="delete_hosts">{{ t("hosts.deleteHosts") }}</option>
        </select></label
      ><template #footer
        >
<UiButton
          :label="t('app.cancel')"
          @click="confirm = undefined" /><UiButton
          danger
          :label="t('app.delete')"
          :loading="deleting"
          @click="deleteItem" />
</template>
</Modal
    ><Modal
      v-if="onboardingImport"
      :title="t('vault.sshImport')"
      wide
      @close="onboardingImport = false"
      >
<PortableView initial="ssh" /><template #footer
        >
<UiButton
          :label="t('app.close')"
          @click="onboardingImport = false" />
</template>
</Modal
  >
</template>
  <div class="toast-stack" aria-live="polite">
    <article
      v-for="notice in s.notices"
      :key="notice.id"
      class="toast"
      :class="{ error: notice.error }"
      :role="notice.error ? 'alert' : 'status'"
    >
      <ShieldCheck :size="20" />
      <div>
        <strong>{{ notice.text }}</strong>
        <details v-if="notice.detail">
          <summary>{{ t("app.details") }}</summary>
          <pre>{{ notice.detail }}</pre>
        </details>
      </div>
      <button
        class="plain"
        :aria-label="t('app.close')"
        @click="s.dismiss(notice.id)"
      >
        <X :size="16" />
      </button>
    </article>
  </div>
</template>
