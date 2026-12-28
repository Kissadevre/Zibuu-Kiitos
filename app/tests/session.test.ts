import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { nextTick } from 'vue';
import { installMock } from '../src/mock/backend';
import { useWorkspace } from '../src/stores/workspace';
import * as api from '../src/api';
import type { WorkspaceLayout } from '../src/bindings';
const layout: WorkspaceLayout = { active: 1, tabs: [{kind:'module',module:'hosts'},{kind:'terminal',direction:'horizontal',panes:[{host_id:null,docker:null},{host_id:'web-01',docker:null}]},{kind:'editor',endpoint_id:'local',path:'/etc/test.conf'}] };
beforeEach(async () => {
  vi.useFakeTimers(); sessionStorage.clear(); window.history.replaceState({}, '', '/?scenario=workspace&sessionRestore=1');
  vi.stubGlobal('matchMedia', vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() })));
  setActivePinia(createPinia()); await installMock();
});
afterEach(() => { vi.restoreAllMocks(); vi.clearAllTimers(); vi.useRealTimers(); clearMocks(); vi.unstubAllGlobals(); });
async function initialize(saved: WorkspaceLayout | null = layout) {
  vi.spyOn(api.session, 'last').mockResolvedValue(saved);
  const s = useWorkspace(); await s.initialize(); return s;
}
describe('session persistence and restore gate', () => {
  it('does not save or connect before the first answer; restores saved active split lazily', async () => {
    const save = vi.spyOn(api.session, 'save'), touch = vi.spyOn(api.vault, 'touch');
    const s = await initialize(); await vi.advanceTimersByTimeAsync(1000);
    expect(s.restoreQuestion).toEqual(layout); expect(save).not.toHaveBeenCalled();
    await s.answerSession(true);
    expect(s.tabs.map(t=>t.activated)).toEqual([false,true,false]); expect(s.activeTab?.direction).toBe('horizontal');
    expect(s.sessionCount).toBe(0); expect(s.tabs[1]?.panes).toHaveLength(2);
    expect(await api.terminal.sessions()).toEqual([]);
    await vi.advanceTimersByTimeAsync(500); expect(save).not.toHaveBeenCalled(); expect(touch).not.toHaveBeenCalled();
    s.closeTab(s.tabs[2]!.id); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(1);
  });
  it('debounces layout changes and ignores title, text, sessions, dirty state and broadcast', async () => {
    const save = vi.spyOn(api.session, 'save'); const s = await initialize(null);
    s.connect(null); await vi.advanceTimersByTimeAsync(300); s.go('keys'); await vi.advanceTimersByTimeAsync(499); expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1); expect(save).toHaveBeenCalledTimes(1);
    const term = s.tabs.find(t=>t.kind==='terminal')!; term.title='other'; term.broadcast=true; term.panes![0]!.sessionId='runtime';
    s.openEditor('local','/test'); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(2);
    s.activeTab!.dirty=true; await vi.advanceTimersByTimeAsync(1000); expect(save).toHaveBeenCalledTimes(2);
  });
  it('serializes saves one at a time, then writes the latest layout after a slow request', async () => {
    let release!:()=>void;
    const save = vi.spyOn(api.session,'save').mockImplementationOnce(()=>new Promise<void>(r=>{release=r;}));
    const s = await initialize(null); s.go('keys'); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(1);
    s.connect(null); s.go('settings'); await vi.advanceTimersByTimeAsync(2000); expect(save).toHaveBeenCalledTimes(1);
    release(); await nextTick(); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(2);
    expect(save.mock.calls[1]?.[0].tabs.map(t=>t.kind)).toEqual(['module','module','terminal','module']);
  });
  it('preserves a dismissed session through switching, reordering and lock/unlock until an open or close', async () => {
    const save = vi.spyOn(api.session,'save'), last = vi.spyOn(api.session,'last'); const s = await initialize();
    s.dismissSession(); s.activate('hosts'); s.reorder('hosts','hosts'); await vi.advanceTimersByTimeAsync(1000); expect(save).not.toHaveBeenCalled();
    await s.lock(); await s.authenticated('Ficticia-Kiitos-2026',false); expect(s.restoreQuestion).toBeNull(); expect(last).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1000); expect(save).not.toHaveBeenCalled();
    s.go('keys'); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(1);
  });
  it('asks again after a lock that came before the answer', async () => {
    const save = vi.spyOn(api.session,'save'); const s = await initialize();
    await s.lock(); expect(s.restoreQuestion).toBeNull();
    await s.authenticated('Ficticia-Kiitos-2026',false); expect(s.restoreQuestion).toEqual(layout);
    await vi.advanceTimersByTimeAsync(1000); expect(save).not.toHaveBeenCalled();
    await s.answerSession(true); expect(s.tabs).toHaveLength(3);
  });
  it('keeps saving after a failed first read, once a tab changes', async () => {
    const save = vi.spyOn(api.session,'save'); vi.spyOn(api.session,'last').mockRejectedValue({code:'io',detail:'failed'});
    const s = useWorkspace(); await s.initialize(); await vi.advanceTimersByTimeAsync(1000); expect(save).not.toHaveBeenCalled();
    s.go('keys'); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(1);
  });
  it('starts fresh only on explicit answer and never saves while locked', async () => {
    const save = vi.spyOn(api.session,'save'); const s = await initialize(); await s.answerSession(false);
    await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledWith({tabs:[{kind:'module',module:'hosts'}],active:0});
    s.connect(null); await s.lock(); await vi.advanceTimersByTimeAsync(1000); expect(save).toHaveBeenCalledTimes(1);
    await s.authenticated('Ficticia-Kiitos-2026',false); expect(s.restoreQuestion).toBeNull();
    await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(2);
  });
  it('reports failed saves only once and keeps tabs usable', async () => {
    vi.spyOn(api.session,'save').mockRejectedValue({code:'io',detail:'failed'}); const s=await initialize(null);
    s.connect(null); await vi.advanceTimersByTimeAsync(500); s.go('keys'); await vi.advanceTimersByTimeAsync(500);
    expect(s.notices.filter(n=>n.error)).toHaveLength(1); expect(s.tabs).toHaveLength(3);
  });
  it('retries an unchanged layout after a while and after unlocking', async () => {
    const save = vi.spyOn(api.session,'save').mockRejectedValueOnce({code:'io',detail:'failed'}).mockRejectedValueOnce({code:'locked',detail:''}); const s=await initialize(null);
    s.connect(null); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(29_000); expect(save).toHaveBeenCalledTimes(1); await vi.advanceTimersByTimeAsync(1000); expect(save).toHaveBeenCalledTimes(2);
    await s.lock(); await vi.advanceTimersByTimeAsync(60_000); expect(save).toHaveBeenCalledTimes(2);
    await s.authenticated('Ficticia-Kiitos-2026',false); await vi.advanceTimersByTimeAsync(500); expect(save).toHaveBeenCalledTimes(3);
    await vi.advanceTimersByTimeAsync(60_000); expect(save).toHaveBeenCalledTimes(3);
  });
  it('does not ask on first run or a lone Hosts session', async () => {
    const s=await initialize({tabs:[{kind:'module',module:'hosts'}],active:0}); expect(s.restoreQuestion).toBeNull();
  });
  it('ignores a late workspace metadata response across lock and unlock', async () => {
    const s = await initialize(null);
    let release!: (value: Awaited<ReturnType<typeof api.vnc.list>>) => void;
    vi.spyOn(api.vnc,'list').mockImplementationOnce(()=>new Promise(r=>{release=r;}));
    const saved = {id:'wall',name:'Wall',layout:{tabs:[{kind:'desktop' as const,desktop_id:'office'}],active:0},created_at:0,updated_at:0};
    const opening=s.openWorkspace(saved);
    await s.lock(); await s.authenticated('Ficticia-Kiitos-2026',false);
    release([]); await opening; expect(s.tabs.map(t=>t.kind)).toEqual(['hosts']);
  });
  it('still asks when the desktops cannot be read, and can try again', async () => {
    const save = vi.spyOn(api.session,'save'), list = vi.spyOn(api.vnc,'list').mockRejectedValue({code:'io',detail:'failed'});
    const wall: WorkspaceLayout = { active:0, tabs:[...layout.tabs,{kind:'desktop',desktop_id:'office'}] };
    const s = await initialize(wall); expect(s.restoreQuestion).toEqual(wall); expect(s.restoreSummary).toEqual({tabs:4,servers:1});
    await s.answerSession(true); expect(s.restoreQuestion).toEqual(wall); await vi.advanceTimersByTimeAsync(1000); expect(save).not.toHaveBeenCalled();
    list.mockRestore(); await s.answerSession(true); expect(s.restoreQuestion).toBeNull(); expect(s.tabs).toHaveLength(4);
  });
  it('goes to the saved tab when a workspace is already open', async () => {
    const s=await initialize(null); s.go('keys'); s.go('settings');
    const saved={id:'w',name:'W',created_at:0,updated_at:0,layout:{active:1,tabs:[{kind:'module' as const,module:'hosts'},{kind:'module' as const,module:'keys'}]}};
    await s.openWorkspace(saved); expect(s.tabs).toHaveLength(3); expect(s.activeId).toBe('keys'); expect(s.module).toBe('keys');
  });
  it('opens workspaces by appending, selecting the first added tab and respecting current objects', async () => {
    const s=await initialize(null); await s.saveWorkspace(null,'Production',layout); expect(s.savedWorkspaces).toHaveLength(1);
    await s.openWorkspace(s.savedWorkspaces[0]!); expect(s.tabs).toHaveLength(3); expect(s.activeTab?.kind).toBe('terminal'); expect(s.tabs[2]?.activated).toBe(false);
    await s.openWorkspace(s.savedWorkspaces[0]!); expect(s.tabs).toHaveLength(4); expect(s.activeTab?.kind).toBe('terminal');
    const saved=s.savedWorkspaces[0]!; await s.saveWorkspace(saved.id,'Renamed',saved.layout); expect(s.savedWorkspaces[0]?.name).toBe('Renamed');
    await s.deleteWorkspace(saved.id); expect(s.savedWorkspaces).toEqual([]);
  });
});
