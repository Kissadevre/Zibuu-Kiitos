import {afterEach,beforeEach,describe,expect,it,vi} from 'vitest'
import {createPinia,setActivePinia} from 'pinia'
import {clearMocks} from '@tauri-apps/api/mocks'
import {emit} from '@tauri-apps/api/event'
import {installMock} from '../src/mock/backend'
import {useWorkspace} from '../src/stores/workspace'
import {terminal,hosts,app,vault} from '../src/api'

beforeEach(async()=>{
 vi.useFakeTimers();sessionStorage.clear();window.history.replaceState({},'', '/?scenario=workspace')
 vi.stubGlobal('matchMedia',vi.fn(()=>({matches:false,addEventListener:vi.fn(),removeEventListener:vi.fn()})))
 setActivePinia(createPinia());await installMock()
})
afterEach(()=>{vi.clearAllTimers();vi.useRealTimers();clearMocks();vi.unstubAllGlobals()})
describe('workspace state and IPC',()=>{
 it('loads real typed IPC data and filters descendant groups, favorites, tags and fuzzy text',async()=>{
  const s=useWorkspace();await s.initialize();expect(s.ready).toBe(true);expect(s.vault.unlocked).toBe(true)
  s.groupFilter='production';expect(s.filteredHosts.map(h=>h.name)).toContain('web-01');expect(s.filteredHosts.map(h=>h.name)).not.toContain('pruebas-01')
  s.favorites=true;s.tagFilter='web';s.search='wb01';expect(s.filteredHosts.map(h=>h.name)).toEqual(['web-01'])
 })
 it('reorders heterogeneous tabs and selects a remaining tab after close',async()=>{
  const s=useWorkspace();await s.initialize();s.go('keys');s.go('settings');s.reorder('settings','hosts');expect(s.tabs[0]?.kind).toBe('settings');s.closeTab('settings');expect(s.activeId).toBe('keys');s.closeTab('keys');s.closeTab('hosts');expect(s.activeTab?.kind).toBe('hosts')
 })
 it('queues prompts and answers each request once without retaining typed secrets',async()=>{
  const s=useWorkspace();await s.initialize()
  await emit('ssh://credential',{request_id:'one',what:'password',host:'one.example.com',username:'operador'})
  await emit('ssh://credential',{request_id:'two',what:'passphrase',host:'two.example.com',username:'operador'})
  expect(s.prompts.map(p=>p.request_id)).toEqual(['one','two']);await s.answer({kind:'secret',value:'fictional-test-value',remember:false});expect(s.prompts.map(p=>p.request_id)).toEqual(['two']);expect(JSON.stringify(s.$state)).not.toContain('fictional-test-value');await s.answer({kind:'secret',value:null,remember:false});expect(s.prompts).toEqual([])
 })
 it('hides workspace state immediately on the lock event and clears prompts and notices',async()=>{
  const s=useWorkspace();await s.initialize();s.connect(null);s.notify('notice');await emit('ssh://credential',{request_id:'secret',what:'password',host:'example.com',username:'operador'});await vault.lock();expect(s.vault.unlocked).toBe(false);expect(s.prompts).toEqual([]);expect(s.notices).toEqual([]);expect(s.tabs.some(t=>t.kind==='terminal')).toBe(true)
 })
 it('rejects entity commands while locked and translates backend errors',async()=>{
  const s=useWorkspace();await s.initialize();await s.lock();await expect(hosts.list()).rejects.toMatchObject({code:'locked'});await s.run(()=>hosts.list());expect(s.notices[0]?.text).toContain('Desbloquéala')
 })
 it('uses a terminal IPC channel for echo and closes the session',async()=>{
  const s=useWorkspace();await s.initialize();const output:Uint8Array[]=[];const handle=await terminal.openLocal(null,80,24,bytes=>output.push(bytes));await vi.advanceTimersByTimeAsync(1);await handle.write('echo hola\r');expect(output.map(b=>new TextDecoder().decode(b)).join('')).toContain('hola');await handle.close();await expect(terminal.sessions()).resolves.toEqual([])
 })
 it('persists settings through the typed contract without sharing a mutable backend object',async()=>{
  const s=useWorkspace();await s.initialize();await s.saveSettings({...s.settings!,theme:'dark',density:'compact'});expect(document.documentElement.classList.contains('dark')).toBe(true);s.settings!.theme='light';expect((await app.getSettings()).theme).toBe('dark')
 })
})
