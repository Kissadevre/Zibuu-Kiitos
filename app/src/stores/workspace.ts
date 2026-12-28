import { optionalModules } from "../utils/navigation";
import { useOperations } from "./operations";
import { useDocker } from "./docker";
import { uiId } from "../utils/ui";
import { computed, ref, watch } from "vue";
import { defineStore } from "pinia";
import * as api from "../api";
import { i18n, FALLBACK, setLanguage } from "../i18n";
import { applyLanguage } from "../utils/language";
import { lowerCase } from "../utils/locale";
import { applyAppearance } from "../theme/tokens";
import type {
  AppInfo,
  AppSettings,
  Group,
  Host,
  Identity,
  SshKey,
  PortForward,
  TunnelStatus,
  KnownHost,
  VaultStatus,
} from "../api";
export type Module =
  | "desktops"
  | "minecraft"
  | "system"
  | "docker"
  | "hosts"
  | "keys"
  | "sftp"
  | "monitoring"
  | "zabbix"
  | "automations"
  | "settings"
  | "tunnels"
  | "identities"
  | "known"
  | "portable";
export interface Pane {
  id: string;
  hostId: string | null;
  sessionId?: string;
  docker?: { hostId: string; container: string; sudo: boolean };
  title: string;
}
export interface WorkspaceTab {
  id: string;
  kind: Module | "terminal" | "detail" | "editor" | "vnc-desktop" | "vnc-mosaic";
  vncId?: string;
  endpointId?: string;
  path?: string;
  dirty?: boolean;
  /** Editor state kept while the vault is locked (the view is unmounted). */
  editorState?: { file: import("../bindings/EditorFile").EditorFile; text: string; baseline: string; backupPath?: string | null };
  title: string;
  hostId?: string;
  panes?: Pane[];
  direction?: "horizontal" | "vertical";
  broadcast?: boolean;
  included?: string[];
}
export type QueuedPrompt =
  | ({ kind: "host_key" } & api.HostKeyPrompt)
  | ({ kind: "credential" } & api.CredentialPrompt);
export const useWorkspace = defineStore("workspace", () => {
  // Unsaved editor text survives a lock (the views are unmounted), so the
  // reload guard lives here, not in the editor view.
  if (typeof window !== "undefined") window.addEventListener("beforeunload", (e) => {
    if (tabs.value.some(tab => tab.kind === "editor" && tab.dirty)) e.preventDefault();
  });
  const ready = ref(false),
    busy = ref(false);
  const vault = ref<VaultStatus>({
    exists: false,
    unlocked: false,
    keyring_available: false,
    remember_on_device: false,
  });
  const settings = ref<AppSettings>(),
    info = ref<AppInfo>();
  const hosts = ref<Host[]>([]),
    groups = ref<Group[]>([]),
    identities = ref<Identity[]>([]),
    keys = ref<SshKey[]>([]),
    forwards = ref<PortForward[]>([]),
    tunnels = ref<TunnelStatus[]>([]),
    known = ref<KnownHost[]>([]);
  const tabs = ref<WorkspaceTab[]>([]),
    activeId = ref("hosts"),
    module = ref<Module>("hosts");
  // The backend asks before quitting while unsaved editor text exists.
  const quitRequested = ref(false);
  watch(
    () => tabs.value.some(tab => tab.kind === "editor" && tab.dirty),
    (unsaved) => { void api.app.setUnsaved(unsaved).catch(() => {}); },
  );
  const pendingCloseId = ref("");
  const prompts = ref<QueuedPrompt[]>([]),
    notices = ref<
      { id: number; text: string; detail?: string; error: boolean }[]
    >([]);
  const selectedHostId = ref(""),
    groupFilter = ref<string | null>(null),
    tagFilter = ref(""),
    favorites = ref(false),
    search = ref("");
  const selectedHost = computed(() =>
    hosts.value.find((h) => h.id === selectedHostId.value),
  );
  const activeTab = computed(() =>
    tabs.value.find((t) => t.id === activeId.value),
  );
  const sessionCount = computed(() =>
    tabs.value.reduce(
      (n, t) => n + (t.panes?.filter((p) => p.sessionId).length || 0),
      0,
    ),
  );
  const filteredHosts = computed(() =>
    hosts.value.filter((h) => {
      const descendants = new Set<string>();
      if (groupFilter.value) {
        descendants.add(groupFilter.value);
        for (let i = 0; i < groups.value.length; i++)
          groups.value.forEach((g) => {
            if (g.parent_id && descendants.has(g.parent_id))
              descendants.add(g.id);
          });
      }
      const fields = [h.name,h.address,h.username,...h.tags,groups.value.find(g=>g.id===h.group_id)?.name];
      const words=lowerCase(search.value.trim()).split(/\s+/).filter(Boolean);
      if(!words.every(word=>fields.some(value=>{
        const hay=lowerCase(value||'');let position=0;
        for(const letter of word){position=hay.indexOf(letter,position);if(position<0)return false;position++}
        return true;
      })))return false;
      return (
        (!groupFilter.value || (!!h.group_id && descendants.has(h.group_id))) &&
        (!favorites.value || h.favorite) &&
        (!tagFilter.value || h.tags.includes(tagFilter.value))
      );
    }),
  );
  watch(i18n.global.locale, () => {
    for (const tab of tabs.value) {
      if (tab.kind === 'terminal') {
        for (const pane of tab.panes || []) {
          if (pane.docker) pane.title = i18n.global.t('docker.shellTitle', { name: pane.docker.container });
          else if (!pane.hostId) pane.title = i18n.global.t('app.local');
        }
        if (tab.panes?.[0]) tab.title = tab.panes[0].title;
      } else if (!['detail', 'editor', 'vnc-desktop', 'vnc-mosaic'].includes(tab.kind)) tab.title = i18n.global.t(`modules.${tab.kind}`);
    }
  }, { flush: 'sync' });
  function notify(text: string, detail?: string, error = false) {
    const id = Date.now() + Math.random();
    notices.value.push({ id, text, detail, error });
    if (!error) setTimeout(() => dismiss(id), 4500);
  }
  function dismiss(id: number) {
    notices.value = notices.value.filter((n) => n.id !== id);
  }
  function error(e: unknown) {
    if (api.isBackendError(e)) {
      if (e.code === "locked" && !vault.value.unlocked) return;
      const key = `errors.${e.code}`;
      notify(
        i18n.global.te(key) ? i18n.global.t(key) : i18n.global.t("app.error"),
        e.detail,
        true,
      );
    } else
      notify(
        i18n.global.t("app.error"),
        e instanceof Error ? e.message : undefined,
        true,
      );
  }
  async function run<T>(action: () => Promise<T>): Promise<T | undefined> {
    try {
      return await action();
    } catch (e) {
      error(e);
    }
  }
  async function refresh() {
    const data = await Promise.all([
      api.hosts.list(),
      api.groups.list(),
      api.identities.list(),
      api.keys.list(),
      api.forwards.list(),
      api.knownHosts.list(),
      api.forwards.status(),
    ]);
    [
      hosts.value,
      groups.value,
      identities.value,
      keys.value,
      forwards.value,
      known.value,
      tunnels.value,
    ] = data;
    if (!selectedHost.value) selectedHostId.value = hosts.value[0]?.id || "";
  }
  function isEnabled(kind: string) {
    return !optionalModules.some(module => module === kind) || !settings.value?.disabled_modules?.includes(kind);
  }
  function disableReason(kind: string) {
    if (kind === 'sftp' && useOperations().activeTransfers > 0) return i18n.global.t('moduleSettings.transferBusy');
    if (kind === 'docker' && useDocker().updating) return i18n.global.t('moduleSettings.dockerBusy');
    if (kind === 'automations' && useOperations().runningAutomations) return i18n.global.t('moduleSettings.automationBusy');
    return '';
  }
  function tabEnabled(tab: WorkspaceTab) {
    return isEnabled(tab.kind === 'vnc-desktop' || tab.kind === 'vnc-mosaic' ? 'desktops' : tab.kind);
  }
  watch(() => settings.value?.disabled_modules, () => {
    const activeClosed = tabs.value.some(tab => tab.id === activeId.value && !tabEnabled(tab));
    tabs.value = tabs.value.filter(tabEnabled);
    if (activeClosed) go('settings');
    else if (!isEnabled(module.value)) module.value = 'hosts';
  }, { flush: 'sync', deep: true });
  function go(kind: Module) {
    if (!isEnabled(kind)) kind = 'hosts';
    module.value = kind;
    let tab = tabs.value.find((t) => t.id === kind);
    if (!tab) {
      tab = { id: kind, kind, title: i18n.global.t(`modules.${kind}`) };
      tabs.value.push(tab);
    }
    activeId.value = kind;
  }
  function activate(id: string) {
    const target = tabs.value.find(t => t.id === id);
    if (target && !tabEnabled(target)) { go("hosts"); return; }
    activeId.value = id;
    const tab = tabs.value.find((t) => t.id === id);
    if (tab?.kind === 'vnc-desktop' || tab?.kind === 'vnc-mosaic') { module.value = 'desktops'; return; }
    if (tab && tab.kind !== "terminal" && tab.kind !== "detail" && tab.kind !== "editor")
      module.value = tab.kind;
  }
  function detail(host: Host) {
    const id = `detail-${host.id}`;
    if (!tabs.value.some((t) => t.id === id))
      tabs.value.push({
        id,
        kind: "detail",
        title: host.name,
        hostId: host.id,
      });
    activeId.value = id;
  }
  function connect(hostId: string | null) {
    const host = hosts.value.find((h) => h.id === hostId);
    const id = uiId();
    tabs.value.push({
      id,
      kind: "terminal",
      title: host?.name || i18n.global.t("app.local"),
      panes: [
        {
          id: uiId(),
          hostId,
          title: host?.name || i18n.global.t("app.local"),
        },
      ],
      direction: "vertical",
      broadcast: false,
      included: [],
    });
    activeId.value = id;
  }
  function openDocker(hostId: string, container: string, sudo: boolean) {
    const id = uiId(), title = i18n.global.t("docker.shellTitle", { name: container });
    tabs.value.push({ id, kind: "terminal", title, panes: [{ id: uiId(), hostId, title, docker: { hostId, container, sudo } }], direction: "vertical", broadcast: false, included: [] });
    activeId.value = id;
  }
  function openVnc(vncId: string, title: string, mosaic = false) {
    if (!isEnabled('desktops')) { go('hosts'); return; }
    const kind = mosaic ? 'vnc-mosaic' : 'vnc-desktop', id = `${kind}-${vncId}`;
    if (!tabs.value.some(tab => tab.id === id)) tabs.value.push({ id, kind, title, vncId });
    module.value = 'desktops'; activeId.value = id;
  }
  function openEditor(endpointId: string, path: string) {
    let tab = tabs.value.find(tab => tab.kind === "editor" && tab.endpointId === endpointId && tab.path === path);
    if (!tab) {
      tab = { id: uiId(), kind: "editor", title: path.replace(/\\/g, "/").split("/").pop() || path, endpointId, path, dirty: false };
      tabs.value.push(tab);
    }
    activeId.value = tab.id;
  }
  function closeTab(id: string, discard = false) {
    if (tabs.value.length === 1 && tabs.value[0]?.kind === "hosts") return;
    if (!discard && tabs.value.find(tab => tab.id === id)?.dirty) { pendingCloseId.value = id; return; }
    pendingCloseId.value = "";
    tabs.value = tabs.value.filter((t) => t.id !== id);
    if (activeId.value === id)
      activeId.value = tabs.value[tabs.value.length - 1]?.id || "";
    if (!tabs.value.length) go("hosts");
  }
  function reorder(from: string, to: string) {
    const list = [...tabs.value],
      start = list.findIndex((t) => t.id === from),
      end = list.findIndex((t) => t.id === to);
    if (start < 0 || end < 0) return;
    const [tab] = list.splice(start, 1);
    if (tab) list.splice(end, 0, tab);
    tabs.value = list;
  }
  async function saveSettings(value: AppSettings) {
    const newlyDisabled = (value.disabled_modules || []).filter(kind => isEnabled(kind));
    if (newlyDisabled.includes('sftp')) useOperations().activeTransfers = await api.sftp.active();
    if (newlyDisabled.includes('automations')) {
      const runs = await api.automations.runs(null, 100);
      if (runs.some(run => run.status === 'running')) throw new Error(i18n.global.t('moduleSettings.automationBusy'));
    }
    for (const kind of newlyDisabled) {
      const reason = disableReason(kind);
      if (reason) throw new Error(reason);
    }
    settings.value = await api.app.saveSettings(value);
    applyAppearance(settings.value.theme, settings.value.density);
    await applyLanguage(settings.value.language);
  }
  function locked() {
    vault.value.unlocked = false;
    pendingCloseId.value = "";
    // Editor tabs stay: their text is kept in `editorState` (hidden while locked).
    for(const p of prompts.value){void api.app.answerPrompt(p.request_id,p.kind==='host_key'?{kind:'host_key',decision:'reject'}:{kind:'secret',value:null,remember:false}).catch(()=>{});}
    notices.value = [];
    prompts.value = [];
  }
  async function lock() {
    await api.vault.lock();
    locked();
  }
  async function authenticated(password: string, remember: boolean) {
    busy.value = true;
    try {
      vault.value = await (vault.value.exists
        ? api.vault.unlock(password, remember)
        : api.vault.create(password, remember));
      await loadSettings();
      await refresh();
      if (!tabs.value.length) go("hosts");
    } finally {
      busy.value = false;
    }
  }
  async function answer(answer: api.PromptAnswer) {
    const prompt = prompts.value[0];
    if (!prompt) return;
    await api.app.answerPrompt(prompt.request_id, answer);
    prompts.value.shift();
  }
  async function loadSettings(reportFailure = false) {
    try {
      settings.value = await api.app.getSettings();
      await applyLanguage(settings.value.language);
    } catch (e) {
      await setLanguage(FALLBACK);
      if (reportFailure) throw e;
    }
  }
  async function initialize() {
    try {
      const result = await Promise.all([
        api.vault.status(),
        api.app.info(),
        loadSettings(),
      ]);
      [vault.value, info.value] = result;
      if (settings.value) applyAppearance(settings.value.theme, settings.value.density);
      await Promise.all([
        api.events.onVaultLocked(locked),
        api.events.onQuitRequested(() => { quitRequested.value = true; }),
        api.logs.stopAll().then(() => () => {}, () => () => {}),
        api.events.onHostKeyPrompt((p) => {
          if(vault.value.unlocked)prompts.value.push({...p,kind:'host_key'});
          else void api.app.answerPrompt(p.request_id,{kind:'host_key',decision:'reject'}).catch(()=>{});
        }),
        api.events.onCredentialPrompt((p) => {
          if(vault.value.unlocked)prompts.value.push({...p,kind:'credential'});
          else void api.app.answerPrompt(p.request_id,{kind:'secret',value:null,remember:false}).catch(()=>{});
        }),
      ]);
      if (vault.value.unlocked) {
        await refresh();
        go("hosts");
      }
    } catch (e) {
      error(e);
    } finally {
      ready.value = true;
    }
  }
  return {
    quitRequested,
    ready,
    busy,
    vault,
    settings,
    info,
    hosts,
    groups,
    identities,
    keys,
    forwards,
    tunnels,
    known,
    tabs,
    activeId,
    module,
    prompts,
    notices,
    selectedHostId,
    groupFilter,
    tagFilter,
    favorites,
    search,
    selectedHost,
    activeTab,
    sessionCount,
    filteredHosts,
    notify,
    dismiss,
    error,
    run,
    refresh,
    go,
    isEnabled,
    disableReason,
    activate,
    detail,
    connect,
    closeTab,
    openEditor,
    openVnc,
    openDocker,
    pendingCloseId,
    reorder,
    saveSettings,
    lock,
    authenticated,
    answer,
    initialize,
    loadSettings,
  };
});
