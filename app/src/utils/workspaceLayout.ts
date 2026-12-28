import type { WorkspaceLayout, LayoutTab, Host, VncDesktopView, VncMosaic } from '../bindings';
import type { Module, WorkspaceTab } from '../stores/workspace';

const modules: readonly Module[] = ['hosts', 'keys', 'sftp', 'docker', 'system', 'minecraft', 'desktops', 'monitoring', 'zabbix', 'automations', 'settings', 'tunnels', 'identities', 'known', 'portable'];
export const MAX_TABS = 200;
export const MAX_PANES = 64;

/** IPC object property order does not make an otherwise identical layout new. */
export function layoutKey(layout: WorkspaceLayout) {
  return JSON.stringify(layout, (_, value: unknown) => value && typeof value === 'object' && !Array.isArray(value) ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b))) : value);
}

/** Whitelist persistent fields; never copy runtime state into a layout. */
export function serializeLayout(tabs: readonly WorkspaceTab[], activeId: string): WorkspaceLayout {
  const result: LayoutTab[] = [];
  let active: number | null = null;
  for (const tab of tabs.slice(0, MAX_TABS)) {
    let saved: LayoutTab | undefined;
    switch (tab.kind) {
      case 'terminal':
        if (tab.panes?.length) saved = { kind: 'terminal', direction: tab.direction || 'vertical', panes: tab.panes.slice(0, MAX_PANES).map(p => ({ host_id: p.docker?.hostId ?? p.hostId, docker: p.docker ? { container: p.docker.container, sudo: p.docker.sudo } : null })) };
        break;
      case 'detail': if (tab.hostId) saved = { kind: 'detail', host_id: tab.hostId }; break;
      case 'editor': if (tab.endpointId && tab.path) saved = { kind: 'editor', endpoint_id: tab.endpointId, path: tab.path }; break;
      case 'vnc-desktop': if (tab.vncId) saved = { kind: 'desktop', desktop_id: tab.vncId }; break;
      case 'vnc-mosaic': if (tab.vncId) saved = { kind: 'mosaic', mosaic_id: tab.vncId }; break;
      default: if (modules.includes(tab.kind)) saved = { kind: 'module', module: tab.kind };
    }
    if (saved) { if (tab.id === activeId) active = result.length; result.push(saved); }
  }
  return { tabs: result, active };
}

export interface LayoutContext {
  hosts: readonly Pick<Host, 'id' | 'name'>[];
  desktops: readonly Pick<VncDesktopView, 'id' | 'name'>[];
  mosaics: readonly Pick<VncMosaic, 'id' | 'name'>[];
  enabled: (module: string) => boolean;
  title: (key: string, params?: Record<string, string>) => string;
  id: () => string;
}
function identity(tab: WorkspaceTab) {
  if (tab.kind === 'terminal') return null;
  if (tab.kind === 'editor') return JSON.stringify([tab.kind, tab.endpointId, tab.path]);
  if (tab.kind === 'detail') return JSON.stringify([tab.kind, tab.hostId]);
  if (tab.kind === 'vnc-desktop' || tab.kind === 'vnc-mosaic') return JSON.stringify([tab.kind, tab.vncId]);
  return tab.kind;
}

/** Adds valid tabs, deduplicates stable objects and selects the saved position. */
export function restoreLayout(layout: WorkspaceLayout, context: LayoutContext, existing: readonly WorkspaceTab[] = []) {
  const tabs: WorkspaceTab[] = [], seen = new Map<string, string>();
  for (const tab of existing) { const key = identity(tab); if (key !== null) seen.set(key, tab.id); }
  let skipped = 0, activeId = '', open = '';
  for (const [index, item] of layout.tabs.entries()) {
    let tab: WorkspaceTab | undefined;
    const hostName = (id: string) => context.hosts.find(h => h.id === id)?.name;
    switch (item.kind) {
      case 'module':
        if (modules.includes(item.module as Module) && context.enabled(item.module)) tab = { id: item.module, kind: item.module as Module, title: context.title(`modules.${item.module}`) };
        break;
      case 'detail': {
        const name = hostName(item.host_id);
        if (name !== undefined) tab = { id: `detail-${item.host_id}`, kind: 'detail', hostId: item.host_id, title: name };
        break;
      }
      case 'terminal': {
        const panes = item.panes.slice(0, MAX_PANES).filter(p => (p.host_id === null || hostName(p.host_id) !== undefined) && (!p.docker || (p.host_id !== null && context.enabled('docker')))).map(p => ({ id: context.id(), hostId: p.host_id, title: p.docker ? context.title('docker.shellTitle', { name: p.docker.container }) : p.host_id === null ? context.title('app.local') : hostName(p.host_id)!, ...(p.docker && p.host_id ? { docker: { hostId: p.host_id, ...p.docker } } : {}) }));
        if (panes.length) tab = { id: context.id(), kind: 'terminal', title: panes[0]!.title, panes, direction: item.direction, broadcast: false, included: [] };
        break;
      }
      case 'editor':
        if (context.enabled('sftp') && (item.endpoint_id === 'local' || hostName(item.endpoint_id) !== undefined)) tab = { id: context.id(), kind: 'editor', endpointId: item.endpoint_id, path: item.path, title: item.path.replace(/\\/g, '/').split('/').pop() || item.path, dirty: false };
        break;
      case 'desktop': case 'mosaic': {
        const mosaic = item.kind === 'mosaic', id = item.kind === 'mosaic' ? item.mosaic_id : item.desktop_id;
        const target = (mosaic ? context.mosaics : context.desktops).find(d => d.id === id);
        const kind = mosaic ? 'vnc-mosaic' : 'vnc-desktop';
        if (target && context.enabled('desktops')) tab = { id: `${kind}-${id}`, kind, vncId: id, title: target.name };
        break;
      }
    }
    if (!tab) { skipped++; continue; }
    const key = identity(tab);
    const known = key === null ? undefined : seen.get(key);
    if (known) {
      open ||= known;
      if (index === layout.active) activeId = known;
      continue;
    }
    if (existing.length + tabs.length >= MAX_TABS) { skipped++; continue; }
    if (key !== null) seen.set(key, tab.id);
    tab.activated = false;
    tabs.push(tab);
    if (index === layout.active) activeId = tab.id;
  }
  return { tabs, activeId: activeId || tabs[0]?.id || open, skipped };
}

export function sessionSummary(layout: WorkspaceLayout, desktops: readonly Pick<VncDesktopView, 'id' | 'host_id' | 'vnc_host' | 'vnc_port'>[] = [], mosaics: readonly Pick<VncMosaic, 'id' | 'desktops'>[] = []) {
  const hosts = new Set<string>();
  const desktopHost = (id: string) => {
    const desktop = desktops.find(d => d.id === id);
    if (desktop) hosts.add(desktop.host_id || `vnc:${desktop.vnc_host}:${desktop.vnc_port}`);
  };
  for (const tab of layout.tabs) {
    if (tab.kind === 'detail') hosts.add(tab.host_id);
    if (tab.kind === 'terminal') tab.panes.forEach(p => { if (p.host_id) hosts.add(p.host_id); });
    if (tab.kind === 'editor' && tab.endpoint_id !== 'local') hosts.add(tab.endpoint_id);
    if (tab.kind === 'desktop') desktopHost(tab.desktop_id);
    if (tab.kind === 'mosaic') mosaics.find(m => m.id === tab.mosaic_id)?.desktops.forEach(desktopHost);
  }
  return { tabs: layout.tabs.length, servers: hosts.size };
}
export function shouldOfferSession(layout: WorkspaceLayout | null) {
  return !!layout?.tabs.length && !(layout.tabs.length === 1 && layout.tabs[0]?.kind === 'module' && layout.tabs[0].module === 'hosts');
}
