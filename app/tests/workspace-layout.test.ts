import { describe, expect, it } from 'vitest';
import type { WorkspaceLayout } from '../src/bindings';
import type { WorkspaceTab } from '../src/stores/workspace';
import { restoreLayout, serializeLayout, shouldOfferSession, sessionSummary, type LayoutContext } from '../src/utils/workspaceLayout';
let serial = 0;
const context: LayoutContext = { hosts: [{ id: 'one', name: 'Current name' }], desktops: [{ id: 'desk', name: 'Current desktop' }], mosaics: [{ id: 'wall', name: 'Current mosaic' }], enabled: () => true, title: (key, params) => params?.name || `translated:${key}`, id: () => `new-${++serial}` };
const layout: WorkspaceLayout = { active: 2, tabs: [
  { kind: 'module', module: 'hosts' }, { kind: 'detail', host_id: 'one' },
  { kind: 'terminal', direction: 'horizontal', panes: [{ host_id: 'one', docker: null }, { host_id: null, docker: null }, { host_id: 'one', docker: { container: 'nginx', sudo: true } }] },
  { kind: 'editor', endpoint_id: 'one', path: '/etc/test.conf' }, { kind: 'editor', endpoint_id: 'local', path: 'C:\\work\\local.txt' },
  { kind: 'desktop', desktop_id: 'desk' }, { kind: 'mosaic', mosaic_id: 'wall' },
] };
describe('workspace layouts', () => {
  it('round trips every tab kind, split order, direction and active index using only persistent fields', () => {
    const restored = restoreLayout(layout, context);
    expect(restored.skipped).toBe(0);
    expect(restored.tabs.map(t => t.kind)).toEqual(['hosts', 'detail', 'terminal', 'editor', 'editor', 'vnc-desktop', 'vnc-mosaic']);
    expect(restored.tabs.every(t => t.activated === false)).toBe(true);
    expect(restored.tabs[1]?.title).toBe('Current name'); expect(restored.tabs[5]?.title).toBe('Current desktop');
    const terminal = restored.tabs[2]!;
    expect(terminal.broadcast).toBe(false); expect(terminal.included).toEqual([]);
    const enriched = restored.tabs.map(t => ({ ...t, title: 'secret title', dirty: true, broadcast: true, included: ['old'], panes: t.panes?.map(p => ({ ...p, sessionId: 'old-session' })) }));
    expect(serializeLayout(enriched, restored.activeId)).toEqual(layout);
    expect(JSON.stringify(serializeLayout(enriched, restored.activeId))).not.toMatch(/secret title|sessionId|dirty|broadcast|included|activated/);
    expect(restoreLayout(layout, context).tabs[2]?.panes?.[0]?.id).not.toBe(terminal.panes?.[0]?.id);
  });
  it('maps every module and skips unknown and disabled modules', () => {
    const names = ['hosts','keys','sftp','docker','system','minecraft','desktops','monitoring','zabbix','automations','settings','tunnels','identities','known','portable'];
    const value: WorkspaceLayout = { active: 3, tabs: [...names, 'future'].map(module => ({ kind: 'module', module })) };
    const result = restoreLayout(value, { ...context, enabled: m => m !== 'docker' });
    expect(result.skipped).toBe(2); expect(result.tabs.map(t => t.kind)).toEqual(names.filter(n => n !== 'docker'));
    expect(result.activeId).toBe('hosts');
  });
  it('drops missing panes, keeps a surviving terminal and skips deleted objects and editor endpoints', () => {
    const value: WorkspaceLayout = { active: 0, tabs: [
      { kind:'terminal', direction:'vertical', panes:[{host_id:'deleted',docker:null},{host_id:null,docker:null}] },
      { kind:'terminal', direction:'vertical', panes:[{host_id:'deleted',docker:null}] },
      { kind:'editor',endpoint_id:'deleted',path:'/test' }, { kind:'detail',host_id:'deleted' },
      { kind:'desktop',desktop_id:'deleted' }, { kind:'mosaic',mosaic_id:'deleted' },
      { kind:'terminal',direction:'vertical',panes:[{host_id:'one',docker:{container:'web',sudo:false}}] },
    ] };
    const result = restoreLayout(value, { ...context, enabled: m => m !== 'docker' });
    expect(result.skipped).toBe(6); expect(result.tabs).toHaveLength(1); expect(result.tabs[0]?.panes).toHaveLength(1);
    expect(result.tabs[0]?.panes?.[0]?.hostId).toBeNull();
  });
  it('does not duplicate stable tabs already open or repeated in one layout; terminals get independent ids', () => {
    const first = restoreLayout(layout, context);
    const twice = restoreLayout(layout, context, first.tabs);
    expect(twice.tabs).toHaveLength(1); expect(twice.tabs[0]?.kind).toBe('terminal'); expect(twice.skipped).toBe(0);
    const duplicate: WorkspaceLayout = { active: 1, tabs: [{kind:'module',module:'keys'},{kind:'module',module:'keys'}] };
    expect(restoreLayout(duplicate, context).tabs).toHaveLength(1);
  });
  it('summarizes unique servers and suppresses only empty or lone Hosts sessions', () => {
    expect(sessionSummary(layout)).toEqual({ tabs: 7, servers: 1 });
    expect(shouldOfferSession(null)).toBe(false); expect(shouldOfferSession({tabs:[],active:null})).toBe(false);
    expect(shouldOfferSession({tabs:[{kind:'module',module:'hosts'}],active:0})).toBe(false);
    expect(shouldOfferSession(layout)).toBe(true);
  });
  it('counts SSH and direct desktop servers once across desktops and mosaics', () => {
    const value: WorkspaceLayout = { active: 0, tabs: [...layout.tabs, {kind:'desktop',desktop_id:'vpn'}] };
    expect(sessionSummary(value, [{id:'desk',host_id:'one',vnc_host:'127.0.0.1',vnc_port:5900},{id:'vpn',host_id:null,vnc_host:'office.example',vnc_port:5900}], [{id:'wall',desktops:['desk','vpn']}])).toEqual({tabs:8,servers:2});
  });
  it('enforces the 200 tab and 64 pane limits when restoring and serializing', () => {
    const terminal: WorkspaceTab = {id:'terminal',kind:'terminal',title:'local',panes:Array.from({length:80},(_,i)=>({id:String(i),hostId:null,title:'local'}))};
    const result = serializeLayout(Array.from({length:220},(_,i)=>({...terminal,id:String(i)})),'1');
    expect(result.tabs).toHaveLength(200); expect(result.tabs[0]).toMatchObject({panes:expect.arrayContaining([expect.objectContaining({host_id:null})])});
    expect(result.tabs[0]?.kind === 'terminal' && result.tabs[0].panes).toHaveLength(64);
    expect(restoreLayout(layout,context,Array.from({length:200},(_,i)=>({...terminal,id:String(i)}))).tabs).toHaveLength(0);
  });
});
