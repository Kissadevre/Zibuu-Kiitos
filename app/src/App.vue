<script setup lang="ts">
import { computed, nextTick, onMounted, onBeforeUnmount, ref, watch, defineAsyncComponent } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter, useRoute } from "vue-router";
import {
  Server,
  Folder,
  Workflow,
  Gamepad2,
  Monitor,
  LayoutGrid,
  KeyRound,
  Activity,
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
  TriangleAlert,
  ArrowLeftRight,
} from "lucide-vue-next";
import { storeToRefs } from "pinia";
import { useNavigation } from "./stores/navigation";
import { moduleIcons, railModules, accessModules, settingsSections, searchShortcut, closeShortcut, isCloseShortcut, isMacPlatform } from "./utils/navigation";
import { useOperations } from "./stores/operations";
import ConflictDialog from "./components/ConflictDialog.vue";
import SudoDialog from "./components/SudoDialog.vue";
import { useSudo } from "./stores/sudo";
const sudo = useSudo();
import { useDocker } from "./stores/docker";
const dockerState = useDocker();
import { useSystem } from "./stores/system";
const systemState = useSystem();
import { useMinecraft } from "./stores/minecraft";
const minecraftState = useMinecraft();
import { useVnc } from "./stores/vnc";
const vncState = useVnc();
const DesktopsView = defineAsyncComponent(() => import("./views/DesktopsView.vue"));
const VncSessionView = defineAsyncComponent(() => import("./views/VncSessionView.vue"));
const MinecraftView = defineAsyncComponent(() => import("./views/MinecraftView.vue"));
const SystemView = defineAsyncComponent(() => import("./views/SystemView.vue"));
const RemoteEditorView = defineAsyncComponent(() => import("./views/EditorView.vue"));
const LogViewerStory = defineAsyncComponent(() => import("./views/LogViewerStory.vue"));
const logStory = import.meta.env.VITE_KIITOS_MOCK === "1" && new URL(window.location.href).searchParams.has("logStory");
import BackupDialog from "./components/BackupDialog.vue";
import { useBackup } from "./stores/backup";
import UpdateDialog from "./components/UpdateDialog.vue";
import { applyAppearance } from "./theme/tokens";
import { useWorkspace, type Module } from "./stores/workspace";
import * as api from "./api";
import type { Host, Group, Identity, PortForward } from "./api";
import VaultScreen from "./views/VaultScreen.vue";
import HostsView from "./views/HostsView.vue";
const DockerView=defineAsyncComponent(()=>import("./views/DockerView.vue"));
const KeysView=defineAsyncComponent(()=>import("./views/KeysView.vue"));
const SettingsView=defineAsyncComponent(()=>import("./views/SettingsView.vue"));
const PortableView=defineAsyncComponent(()=>import("./views/PortableView.vue"));
const TunnelsView=defineAsyncComponent(()=>import("./views/TunnelsView.vue"));
const TerminalView=defineAsyncComponent(()=>import("./views/TerminalView.vue"));
const SftpView=defineAsyncComponent(()=>import("./views/SftpView.vue"));
const MonitoringView=defineAsyncComponent(()=>import("./views/MonitoringView.vue"));
const ZabbixView=defineAsyncComponent(()=>import("./views/ZabbixView.vue"));
const AutomationsView=defineAsyncComponent(()=>import("./views/AutomationsView.vue"));
const RecordsView=defineAsyncComponent(()=>import("./views/RecordsView.vue"));
const HostDetail=defineAsyncComponent(()=>import("./components/HostDetail.vue"));
import GroupBranch from "./components/GroupBranch.vue";
const EntityEditor=defineAsyncComponent(()=>import("./components/EntityEditor.vue"));
import PromptDialog from "./components/PromptDialog.vue";
const CommandPalette=defineAsyncComponent(()=>import("./components/CommandPalette.vue"));
import UiButton from "./components/UiButton.vue";
import BrandLogo from "./components/BrandLogo.vue";
import Modal from "./components/Modal.vue";
import WorkspaceDialogs from "./components/WorkspaceDialogs.vue";
import SavedWorkspaces from "./components/SavedWorkspaces.vue";
const o = useOperations();
const b = useBackup();
const monitorGroups=computed(()=>[...new Set(o.monitors.map(m=>m.monitor.group_name).filter((g):g is string=>!!g))]);
const s = useWorkspace(),
  { t } = useI18n(),
  router = useRouter(),
  route = useRoute();
const navigation = useNavigation();
const { collapsed } = storeToRefs(navigation);
const automationView = ref<InstanceType<typeof AutomationsView>>();
const shortcut = searchShortcut(navigator.userAgent);
const tabShortcut = computed(() => closeShortcut(navigator.userAgent));
const accessActive = computed(() => accessModules.some(module => module === s.module));
const tabStrip = ref<HTMLElement>();
async function revealActiveTab() {
  await nextTick();
  tabStrip.value?.querySelector('.workspace-tab.selected')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
function scrollTabs(event: globalThis.WheelEvent) {
  const strip = tabStrip.value;
  if (!strip || event.ctrlKey || Math.abs(event.deltaX) > Math.abs(event.deltaY) || strip.scrollWidth <= strip.clientWidth) return;
  event.preventDefault();
  strip.scrollLeft += event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? strip.clientWidth : 1);
}
function tabKey(event: KeyboardEvent, id: string) {
  const index = s.tabs.findIndex(tab => tab.id === id);
  const target = event.key === 'Home' ? 0 : event.key === 'End' ? s.tabs.length - 1 : event.key === 'ArrowRight' ? (index + 1) % s.tabs.length : event.key === 'ArrowLeft' ? (index - 1 + s.tabs.length) % s.tabs.length : -1;
  if (target < 0) return;
  event.preventDefault();
  const tab = s.tabs[target];
  if (!tab) return;
  s.activate(tab.id);
  void nextTick(() => tabStrip.value?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus());
}
const quitting = ref(false);
let quitOpener: HTMLElement | null = null;
watch(() => s.quitRequested, requested => {
  if (requested) quitOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  else {
    const target = quitOpener; quitOpener = null;
    void nextTick(() => { if (target?.isConnected) target.focus(); });
  }
}, { flush: 'sync' });
async function quit() {
  if (quitting.value) return;
  quitting.value = true;
  try { await api.app.quit(); s.quitRequested = false; }
  catch (e) { s.error(e); }
  finally { quitting.value = false; }
}
const sidebarWidth = ref(244),
  palette = ref(false),
  onboardingImport = ref(false),
  dragTab = ref("");
watch(() => [s.activeId, collapsed.value, sidebarWidth.value, s.tabs.map(tab => tab.id).join(',')], revealActiveTab, { flush: 'post' });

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
const downMonitors = computed(() => o.monitors.filter(m => m.status === 'down').length);
const open = computed(
  () => s.ready && s.vault.unlocked && !!s.settings?.onboarding_done,
);
const allTags = computed(() =>
  [...new Set(s.hosts.flatMap((h) => h.tags))].sort(),
);
const vncActive = computed(() => open.value && ['desktops', 'vnc-desktop', 'vnc-mosaic'].includes(s.activeTab?.kind || ''));
watch(vncActive, (active, previous) => { if (!active && previous) void api.vnc.closeAll().catch(e => { if (s.vault.unlocked) s.error(e); }); });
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
  void router.replace(`/${s.module}`);
}
function activity() {
  if (s.vault.unlocked && Date.now() - lastTouch > 30000) {
    lastTouch = Date.now();
    void s.run(() => api.vault.touch());
  }
}
function key(e: KeyboardEvent) {
  activity();
  if (isCloseShortcut(e, navigator.userAgent)) {
    const target = e.target instanceof globalThis.Element ? e.target : document.activeElement;
    const remoteFocus = target?.closest('.terminal-pane, .vnc-screen');
    if (!isMacPlatform(navigator.userAgent) && !e.shiftKey && remoteFocus) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.repeat || !open.value || palette.value || s.prompts.length || sudo.current || s.pendingCloseId || s.quitRequested || document.querySelector('[role="dialog"][aria-modal="true"]')) return;
    if (s.activeId) s.closeTab(s.activeId);
    return;
  }
  if (open.value && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k" && (palette.value || !document.querySelector('[role="dialog"][aria-modal="true"]'))) {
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
      sudo.reset();
      dockerState.resetAccess();
      systemState.reset();
      minecraftState.reset();
      vncState.reset();
      editor.value = undefined;
      confirm.value = undefined;
      palette.value = false;
      onboardingImport.value = false;
      o.onLock();
      b.onLocked();
    } else {
      void o.refresh();
      void o.startupUpdate();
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
        "docker",
        "system",
        "minecraft",
        "desktops",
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
      go(value as Module);
  },
);
onMounted(async () => {
  window.addEventListener("keydown", key, true);
  window.addEventListener("resize", revealActiveTab);
  systemTheme.addEventListener("change",updateSystemTheme);
  window.addEventListener("mousemove", activity);
  await s.initialize();
  await o.start();
  await o.refresh();
  await o.startupUpdate();
  const initial = route.params.module;
  if (
    !s.restoreQuestion &&
    open.value &&
    typeof initial === "string" &&
    ["keys", "settings", "tunnels", "portable", "identities", "known", "sftp", "docker", "system", "minecraft", "desktops", "monitoring", "zabbix", "automations"].includes(
      initial,
    )
  )
    go(initial as Module);
  poll = setInterval(() => {
    if (s.vault.unlocked)
      void s.run(async () => { const tunnels = await api.forwards.status(); if(s.vault.unlocked)s.tunnels=tunnels; });
    if(s.vault.unlocked)void o.refresh();
  }, 3000);
});
onBeforeUnmount(() => {
  window.removeEventListener("keydown", key, true);
  window.removeEventListener("resize", revealActiveTab);
  systemTheme.removeEventListener("change",updateSystemTheme);
  window.removeEventListener("mousemove", activity);
  clearInterval(poll);
  o.stop();
});
</script>
<template>
  <div v-if="!s.ready" class="loading-screen" role="status">
    <BrandLogo variant="symbol" decorative />
    <p>{{ t("app.loading") }}</p>
  </div>
  <div
    v-show="open"
    class="app-shell"
    :class="{ 'no-sidebar': collapsed }"
    :inert="!open"
    :aria-hidden="!open"
    :style="{ '--sidebar-width': collapsed ? '0px' : `${sidebarWidth}px` }"
  >
    <nav class="module-rail" :aria-label="t('app.brand')">
      <div class="rail-brand" aria-hidden="true"><BrandLogo variant="small-symbol" decorative /></div>
      <button
        v-for="item in railModules.filter(s.isEnabled)"
        :key="item"
        :class="{ active: s.module === item }"
        :aria-label="t(`modules.${item}`)"
        :aria-current="s.module === item ? 'page' : undefined"
        :title="t(`modules.${item}`)"
        @click="go(item)"
      >
        <component :is="moduleIcons[item]" :size="22" /><span>{{ t(['automations', 'monitoring'].includes(item) ? `rail.${item}` : `modules.${item}`) }}</span>
</button
      ><button
        class="rail-settings"
        :class="{ active: s.module === 'settings' }"
        :aria-label="t('modules.settings')"
        @click="go('settings')"
      >
        <component :is="moduleIcons.settings" :size="22" /><span>{{ t("modules.settings") }}</span>
      </button>
    </nav>
    <aside v-show="!collapsed" class="context-sidebar" :aria-label="t(`modules.${s.module}`)">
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
        <SavedWorkspaces />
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
          <p>{{ t("app.protected") }}</p>
        </div>
</template
      ><template v-else-if="s.module === 'minecraft'"><button class="sidebar-item" :class="{ selected: !minecraftState.selectedId }" @click="minecraftState.selectedId = ''; go('minecraft')"><Gamepad2 :size="17" />{{ t('minecraft.servers') }}<span class="count">{{ minecraftState.servers.length }}</span></button><button v-for="server in minecraftState.servers" :key="server.id" class="sidebar-item" :class="{ selected: minecraftState.selectedId === server.id }" @click="minecraftState.selectedId = server.id; go('minecraft')"><Terminal :size="16" /><span>{{ server.name }}</span></button><div class="sidebar-note"><p>{{ t('minecraft.sshHint') }}</p></div></template><template v-else-if="s.module === 'system'"><div class="sidebar-section-title">{{ t('system.host') }}</div><button v-for="host in s.hosts" :key="host.id" class="sidebar-item" :class="{ selected: systemState.hostId === host.id }" @click="systemState.hostId = host.id; go('system')"><Server :size="16" />{{ host.name }}</button></template><template v-else-if="s.module === 'docker'"><div class="sidebar-section-title">{{ t('docker.host') }}</div><button v-for="host in s.hosts" :key="host.id" class="sidebar-item" :class="{ selected: dockerState.hostId === host.id }" :disabled="dockerState.updating && dockerState.hostId !== host.id" :title="dockerState.updating && dockerState.hostId !== host.id ? t('docker.hostSwitchBlocked') : undefined" @click="dockerState.selectHost(host.id); go('docker')"><Server :size="16" />{{ host.name }}</button></template><template v-else-if="s.module === 'settings'">
        <button v-for="item in settingsSections" :key="item" class="sidebar-item" :class="{ selected: navigation.settingsSection === item }" :aria-current="navigation.settingsSection === item ? 'page' : undefined" @click="navigation.settingsSection = item">{{ t(`settings.${item}`) }}</button>
        <button class="sidebar-item" @click="go('portable')">{{ t('modules.portable') }}</button>
      </template><template v-else-if="s.module === 'automations'">
        <div class="sidebar-section-title">{{ t('rail.automations') }}</div>
        <button v-for="item in automationView?.items" :key="item.id" class="sidebar-item" :class="{ selected: automationView?.selected === item.id }" :aria-current="automationView?.selected === item.id ? 'page' : undefined" :disabled="automationView?.busy" @click="automationView?.select(item.id)"><component :is="moduleIcons.automations" :size="16" /><span>{{ item.name }}</span></button>
        <p v-if="!automationView?.items.length" class="sidebar-note">{{ t('app.empty') }}</p>
      </template><template v-else-if="s.module === 'desktops'">
        <button class="sidebar-item" :class="{ selected: vncState.section === 'desktops' && s.activeTab?.kind === 'desktops' }" @click="vncState.section = 'desktops'; go('desktops')"><Monitor :size="17" />{{ t('vnc.desktops') }}<span class="count">{{ vncState.desktops.length }}</span></button>
        <button class="sidebar-item" :class="{ selected: vncState.section === 'mosaics' && s.activeTab?.kind === 'desktops' }" @click="vncState.section = 'mosaics'; go('desktops')"><LayoutGrid :size="17" />{{ t('vnc.mosaics') }}<span class="count">{{ vncState.mosaics.length }}</span></button>
        <div class="sidebar-note"><p>{{ t('vnc.sshHint') }}</p></div>
      </template><template v-else-if="s.module === 'monitoring'">
        <button class="sidebar-item" :class="{selected:!o.monitorGroup}" @click="o.monitorGroup=''"> <Activity :size="17" />{{ t('app.all') }}<span class="count">{{ o.monitors.length }}</span></button>
        <button v-for="group in monitorGroups" :key="group" class="sidebar-item" :class="{selected:o.monitorGroup===group}" @click="o.monitorGroup=group"><Server :size="16" />{{ group }}<span class="count">{{ o.monitors.filter(m=>m.monitor.group_name===group).length }}</span></button>
        <div class="sidebar-note"><p>{{ t('monitoring.openNote') }}</p></div>
      </template><template v-else-if="s.module === 'zabbix'">
        <button class="sidebar-item" :class="{selected:!o.zabbixServer}" @click="o.zabbixServer=''"><Server :size="17" />{{ t('zabbix.allServers') }}</button>
        <button v-for="server in o.problems" :key="server.server_id" class="sidebar-item" :class="{selected:o.zabbixServer===server.server_id}" @click="o.zabbixServer=server.server_id"><TriangleAlert v-if="!server.ok" class="warning-text" :size="16" /><Server v-else :size="16" />{{ server.server_name }}<span class="count">{{ server.problems.length }}</span></button>
        <div class="sidebar-note"><p>{{ t('zabbix.readOnlyHint') }}</p></div>
      </template><template v-else-if="s.module === 'sftp'">
        <div class="sidebar-section-title">{{ t('sftp.endpoints') }}</div><button class="sidebar-item" @click="s.selectedHostId=''">{{ t('sftp.local') }}</button><button v-for="host in s.hosts" :key="host.id" class="sidebar-item" @click="s.selectedHostId=host.id"><Server :size="16" />{{ host.name }}</button><div class="sidebar-note"><p>{{ t('sftp.remoteRelay') }}</p></div>
      </template><template v-else-if="accessActive">
        <button v-for="item in accessModules" :key="item" class="sidebar-item" :class="{ selected: s.module === item }" :aria-current="s.module === item ? 'page' : undefined" @click="go(item)"><component :is="moduleIcons[item]" :size="16" /><span>{{ t(`modules.${item}`) }}</span><span v-if="item === 'tunnels'" class="count">{{ s.tunnels.length }}</span></button>
      </template>
      <div class="sidebar-bottom">
        <button class="sidebar-item" @click="palette = true">
          <Search :size="16" /><span>{{ t("app.search") }}</span
          ><kbd>{{ shortcut }}</kbd>
</button
        ><button v-if="!accessActive" class="sidebar-item" @click="go('tunnels')">
          <Cable :size="16" />{{ t("tunnels.title")
          }}<span class="count">{{ s.tunnels.length }}</span>
</button
        ><button v-if="!accessActive" class="sidebar-item" @click="go('identities')">
          <UsersRound :size="16" />{{ t("modules.identities") }}
</button
        ><button v-if="!accessActive" class="sidebar-item" @click="go('known')">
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
      <div class="workspace-tab-bar">
        <button
          v-if="collapsed"
          class="plain expand-sidebar"
          :aria-label="t('app.expand')"
          @click="collapsed = false"
        >
          <PanelLeftOpen :size="19" />
        </button>
        <div ref="tabStrip" class="workspace-tabs" role="tablist" :aria-label="t('app.brand')" @wheel="scrollTabs">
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
            :tabindex="tab.id === s.activeId ? 0 : -1"
            @keydown="tabKey($event, tab.id)"
            @focus="($event.target as HTMLElement).scrollIntoView({ block: 'nearest', inline: 'nearest' })"
            @click="s.activate(tab.id)"
          >
            <component :is="moduleIcons[tab.kind]" :size="16" /><span>{{ tab.title }}<span v-if="tab.dirty" class="dirty-dot" :aria-label="t('editor.unsaved')"> ●</span></span>
</button
          ><button
            class="plain close-tab"
            :aria-label="t('app.closeTab', { name: tab.title })"
            :title="`${t('app.closeTab', { name: tab.title })} (${tabShortcut})`"
            @click="s.closeTab(tab.id)"
          >
            <X :size="14" />
          </button>
        </div>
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
        <div v-if="logStory && open" class="tab-panel"><LogViewerStory /></div>
        <template v-for="tab in s.tabs" :key="tab.id"
          >
<div
            v-if="tab.activated !== false && (tab.kind === 'terminal' || (tab.kind === 'editor' && open))"
            :id="`workspace-${tab.id}`"
            v-show="tab.id === s.activeId && !logStory"
            class="tab-panel"
            role="tabpanel"
          >
            <RemoteEditorView v-if="tab.kind === 'editor'" :tab="tab" :active="tab.id === s.activeId" /><TerminalView v-else :tab="tab" />
</div
        >
</template>
        <div
          v-if="s.activeTab?.kind !== 'terminal' && s.activeTab?.kind !== 'editor' && !logStory"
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
          /><DesktopsView v-else-if="s.activeTab?.kind === 'desktops' && open" /><VncSessionView v-else-if="(s.activeTab?.kind === 'vnc-desktop' || s.activeTab?.kind === 'vnc-mosaic') && open" :id="s.activeTab.vncId!" :key="s.activeId" :mosaic="s.activeTab.kind === 'vnc-mosaic'" /><MinecraftView v-else-if="s.activeTab?.kind === 'minecraft' && open" /><SystemView v-else-if="s.activeTab?.kind === 'system' && open" /><DockerView v-else-if="s.activeTab?.kind === 'docker' && open" /><SftpView v-else-if="s.activeTab?.kind === 'sftp' && open" /><MonitoringView v-else-if="s.activeTab?.kind === 'monitoring' && open" /><ZabbixView v-else-if="s.activeTab?.kind === 'zabbix' && open" /><AutomationsView ref="automationView" v-else-if="s.activeTab?.kind === 'automations' && open" /><HostDetail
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
      ><button v-if="s.isEnabled('monitoring')" @click="go('monitoring')"><Activity :size="15" :class="downMonitors > 0 ? 'danger-text' : o.up===o.monitors.length?'success-text':'warning-text'" />{{ t('monitoring.summary',{up:o.up,total:o.monitors.length}) }}<span v-if="downMonitors > 0" class="danger-text"> · {{ t('monitoring.downCount', { count: downMonitors }) }}</span></button><button v-if="s.isEnabled('zabbix')" @click="go('zabbix')"><TriangleAlert :size="15" :class="{'warning-text':o.problemCount>0}" />{{ t('zabbix.problemCount',{count:o.problemCount}) }}</button><button v-if="s.isEnabled('sftp')" @click="go('sftp')"><ArrowLeftRight :size="15" />{{ t('sftp.activeCount',{count:o.activeTransfers}) }}</button><span class="status-version"
        ><Info :size="15" />{{ s.info?.version }}</span
      >
    </footer>
  </div>
  <WorkspaceDialogs :available="open && !onboardingImport && !s.prompts.length && !sudo.current" /><ConflictDialog /><UpdateDialog /><BackupDialog /><SudoDialog />
  <Modal v-if="s.quitRequested" :title="t('editor.quitTitle')" :blocking="quitting" @close="s.quitRequested = false">
    <p>{{ t('editor.quitDescription', { count: s.tabs.filter(tab => tab.kind === 'editor' && tab.dirty).length }) }}</p>
    <template #footer><UiButton :label="t('app.cancel')" :disabled="quitting" @click="s.quitRequested = false" /><UiButton danger :label="t('editor.quitDiscard')" :loading="quitting" :disabled="quitting" @click="quit" /></template>
  </Modal>
  <Modal v-if="s.pendingCloseId" :title="t('editor.closeTitle')" @close="s.pendingCloseId = ''">
    <p>{{ t('editor.closeDescription', { name: s.tabs.find(tab => tab.id === s.pendingCloseId)?.title }) }}</p>
    <template #footer><UiButton :label="t('app.cancel')" @click="s.pendingCloseId = ''" /><UiButton danger :label="t('editor.discard')" @click="s.closeTab(s.pendingCloseId, true)" /></template>
  </Modal>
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
        ><span class="select-control"><select v-model="deleteMode">
          <option value="move_to_parent">{{ t("hosts.moveParent") }}</option>
          <option value="delete_hosts">{{ t("hosts.deleteHosts") }}</option>
        </select></span></label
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
