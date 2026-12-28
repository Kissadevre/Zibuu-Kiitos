import type { SavedWorkspace, WorkspaceLayout } from '../bindings';
import { uiId } from '../utils/ui';

/** Opt-in restore fixtures keep older mock scenarios independent on reload. */
export function createWorkspacesMock(enabled: boolean) {
  const read = <T>(key: string, fallback: T): T => {
    try { return JSON.parse(sessionStorage.getItem(key) || 'null') as T ?? fallback; } catch { return fallback; }
  };
  let last = read<WorkspaceLayout | null>('kiitos-mock-session', null);
  let saved = read<SavedWorkspace[]>('kiitos-mock-workspaces', []);
  const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value));
  async function call(command: string, args: Record<string, unknown>) {
    switch (command) {
      case 'session_last': return enabled ? clone(last) : null;
      case 'session_save':
        if (new URL(window.location.href).searchParams.has('failSessionSave')) throw { code: 'io', detail: 'Mock session save failed' };
        last = clone(args.layout as WorkspaceLayout); sessionStorage.setItem('kiitos-mock-session', JSON.stringify(last)); return;
      case 'workspace_list': return clone(saved).sort((a, b) => a.name.localeCompare(b.name));
      case 'workspace_save': {
        const name = String(args.name).trim(), id = args.id as string | null, layout = clone(args.layout as WorkspaceLayout);
        if (!name || Array.from(name).length > 80 || !layout.tabs.length || layout.tabs.length > 200 || layout.tabs.some(t => t.kind === 'terminal' && (!t.panes.length || t.panes.length > 64))) throw { code: 'invalid', detail: '' };
        const target = id ? saved.find(w => w.id === id) : { id: uiId(), name, layout, created_at: Date.now(), updated_at: Date.now() };
        if (!target) throw { code: 'not_found', detail: '' };
        if (!id) saved.push(target);
        Object.assign(target, { name, layout, updated_at: Date.now() });
        sessionStorage.setItem('kiitos-mock-workspaces', JSON.stringify(saved)); return;
      }
      case 'workspace_delete': saved = saved.filter(w => w.id !== args.id); sessionStorage.setItem('kiitos-mock-workspaces', JSON.stringify(saved)); return;
    }
  }
  return { handles: (cmd: string) => ['session_last', 'session_save', 'workspace_list', 'workspace_save', 'workspace_delete'].includes(cmd), call };
}
