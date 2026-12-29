import { optionalModules } from "../utils/navigation";
import { MAX_TABS, layoutKey, restoreLayout, serializeLayout, shouldOfferSession, sessionSummary } from '../utils/workspaceLayout';
import type { WorkspaceLayout, SavedWorkspace } from '../bindings';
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
  /** Restored views wait for their first activation before mounting. */
  activated?: boolean;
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
  const savedWorkspaces = ref<SavedWorkspace[]>([]), restoreQuestion = ref<WorkspaceLayout | null>(null), sessionChecking = ref(false);
  const restoreSummary = ref({ tabs: 0, servers: 0 });
  const workspaceAction = ref<{ kind: 'save' | 'rename' | 'update' | 'delete'; id?: string } | null>(null);
  let sessionChecked = false, saveAllowed = false, dismissedTabs = '', persisted = '', saving = false, saveErrorShown = false, lockGeneration = 0;
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  const layoutJson = computed(() => layoutKey(serializeLayout(tabs.value, activeId.value)));
  const tabIds = () => JSON.stringify(tabs.value.map(t => t.id).sort());
  function scheduleSave(delay = 500) {
    clearTimeout(saveTimer);
    if (!vault.value.unlocked || !saveAllowed || sessionChecking.value || restoreQuestion.value) return;
    saveTimer = setTimeout(() => { void saveSession(); }, delay);
  }
  async function saveSession() {
    if (saving || !vault.value.unlocked || !saveAllowed || sessionChecking.value || restoreQuestion.value) return;
    const json = layoutJson.value;
    if (json === persisted) return;
    saving = true;
    let failed = false;
    try { await api.session.save(JSON.parse(json) as WorkspaceLayout); persisted = json; }
    catch { failed = true; if (!saveErrorShown && vault.value.unlocked) { saveErrorShown = true; notify(i18n.global.t('workspace.saveSessionFailed'), undefined, true); } }
    finally { saving = false; if (layoutJson.value !== json) scheduleSave(); else if (failed) scheduleSave(30_000); }
  }
  watch(layoutJson, () => {
    // Dismissing the question preserves the previous session until a tab is
    // explicitly opened or closed; switching/reordering alone does not count.
    if (!saveAllowed && dismissedTabs && tabIds() !== dismissedTabs) { saveAllowed = true; dismissedTabs = ''; }
    scheduleSave();
  }, { flush: 'sync' });
  watch(activeId, id => {
    const tab = tabs.value.find(t => t.id === id);
    if (tab) tab.activated = true;
  }, { flush: 'sync' });
  async function checkSession() {
    if (sessionChecked) { scheduleSave(); return; }
    const generation = lockGeneration;
    sessionChecked = true; sessionChecking.value = true;
    try {
      const [layout, saved] = await Promise.all([api.session.last(), api.workspaces.list()]);
      if (!vault.value.unlocked || generation !== lockGeneration) return;
      savedWorkspaces.value = saved;
      persisted = layout ? layoutKey(layout) : '';
      if (shouldOfferSession(layout) && layout) {
        const hasVnc = isEnabled('desktops') && layout.tabs.some(t => t.kind === 'desktop' || t.kind === 'mosaic');
        // Only for the count of servers: without it the question is the same.
        const [desktops, mosaics] = hasVnc ? await Promise.all([api.vnc.list(), api.vnc.mosaics()]).catch(() => [[], []] as [[], []]) : [[], []];
        if (!vault.value.unlocked || generation !== lockGeneration) return;
        restoreSummary.value = sessionSummary(layout, desktops, mosaics);
        restoreQuestion.value = layout;
      }
      else saveAllowed = true;
    } catch (e) {
      if (generation !== lockGeneration) return;
      // Unknown previous session: keep it until a tab is opened or closed.
      dismissedTabs = tabIds();
      error(e);
    }
    finally { sessionChecking.value = false; scheduleSave(); }
  }
  async function materialize(layout: WorkspaceLayout, append = false) {
    if (!vault.value.unlocked) return;
    const generation = lockGeneration;
    // Only metadata is read here. Connections and file reads belong to views.
    const needsVnc = isEnabled('desktops') && layout.tabs.some(t => t.kind === 'desktop' || t.kind === 'mosaic');
    const [desktops, mosaics] = needsVnc ? await Promise.all([api.vnc.list(), api.vnc.mosaics()]) : [[], []];
    if (!vault.value.unlocked || generation !== lockGeneration) return;
    const result = restoreLayout(layout, { hosts: hosts.value, desktops, mosaics, enabled: isEnabled, title: (key, params) => i18n.global.t(key, params || {}), id: uiId }, append ? tabs.value : []);
    tabs.value = append ? [...tabs.value, ...result.tabs] : result.tabs;
    if (result.activeId) activate(append ? result.tabs[0]?.id ?? result.activeId : result.activeId);
    else if (!tabs.value.length) go('hosts');
    if (result.skipped) notify(i18n.global.t('workspace.skipped', { count: result.skipped }));
  }
  async function answerSession(restore: boolean) {
    const layout = restoreQuestion.value;
    if (!layout || sessionChecking.value) return;
    const generation = lockGeneration;
    sessionChecking.value = true;
    try {
      if (restore) await materialize(layout);
      else { tabs.value = []; go('hosts'); }
      if (!vault.value.unlocked || generation !== lockGeneration) return;
      restoreQuestion.value = null; saveAllowed = true; dismissedTabs = '';
    } catch (e) { error(e); }
    finally { sessionChecking.value = false; scheduleSave(); }
  }
  function dismissSession() {
    restoreQuestion.value = null;
    tabs.value = []; go('hosts');
    saveAllowed = false; dismissedTabs = tabIds();
    clearTimeout(saveTimer);
  }
  async function reloadWorkspaces() {
    if (!vault.value.unlocked) return;
    const generation = lockGeneration, saved = await api.workspaces.list();
    if (vault.value.unlocked && generation === lockGeneration) savedWorkspaces.value = saved;
  }
  async function openWorkspace(saved: SavedWorkspace) { await materialize(saved.layout, true); }
  async function saveWorkspace(id: string | null, name: string, layout = serializeLayout(tabs.value, activeId.value)) {
    if (!vault.value.unlocked) return;
    await api.workspaces.save(id, name, layout); await reloadWorkspaces();
  }
  async function deleteWorkspace(id: string) { if (!vault.value.unlocked) return; await api.workspaces.remove(id); await reloadWorkspaces(); }
  function canAddTab() {
    if (tabs.value.length < MAX_TABS) return true;
    notify(i18n.global.t('workspace.tabLimit'), undefined, true); return false;
  }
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
    // Failed commands are already in the log; this adds the rest.
    if (!api.isBackendError(e)) api.logError("interface", e);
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
      if (!canAddTab()) return;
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
    if (tab) tab.activated = true;
    if (tab?.kind === 'vnc-desktop' || tab?.kind === 'vnc-mosaic') { module.value = 'desktops'; return; }
    if (tab && tab.kind !== "terminal" && tab.kind !== "detail" && tab.kind !== "editor")
      module.value = tab.kind;
  }
  function detail(host: Host) {
    const id = `detail-${host.id}`;
    if (!tabs.value.some((t) => t.id === id)) {
      if (!canAddTab()) return;
      tabs.value.push({
        id,
        kind: "detail",
        title: host.name,
        hostId: host.id,
      });
    }
    activeId.value = id;
  }
  function connect(hostId: string | null) {
    if (!canAddTab()) return;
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
    if (!canAddTab()) return;
    const id = uiId(), title = i18n.global.t("docker.shellTitle", { name: container });
    tabs.value.push({ id, kind: "terminal", title, panes: [{ id: uiId(), hostId, title, docker: { hostId, container, sudo } }], direction: "vertical", broadcast: false, included: [] });
    activeId.value = id;
  }
  function openVnc(vncId: string, title: string, mosaic = false) {
    if (!isEnabled('desktops')) { go('hosts'); return; }
    const kind = mosaic ? 'vnc-mosaic' : 'vnc-desktop', id = `${kind}-${vncId}`;
    if (!tabs.value.some(tab => tab.id === id)) { if (!canAddTab()) return; tabs.value.push({ id, kind, title, vncId }); }
    module.value = 'desktops'; activeId.value = id;
  }
  function openEditor(endpointId: string, path: string) {
    let tab = tabs.value.find(tab => tab.kind === "editor" && tab.endpointId === endpointId && tab.path === path);
    if (!tab) {
      if (!canAddTab()) return;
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
    lockGeneration++;
    // Locked before an answer: ask again after unlocking.
    if (sessionChecking.value || restoreQuestion.value) { sessionChecked = false; restoreQuestion.value = null; }
    clearTimeout(saveTimer);
    workspaceAction.value = null;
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
      await checkSession();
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
        await checkSession();
      }
    } catch (e) {
      error(e);
    } finally {
      ready.value = true;
    }
  }
  return {
    savedWorkspaces, restoreQuestion, restoreSummary, sessionChecking, workspaceAction,
    reloadWorkspaces, answerSession, dismissSession, openWorkspace, saveWorkspace, deleteWorkspace,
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
