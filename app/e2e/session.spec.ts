import { test, expect, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { resolve } from 'node:path';
import type { WorkspaceLayout } from '../src/bindings';
const dialogName = '¿Restaurar la sesión anterior?';
const master = 'Ficticia-Kiitos-2026';
const layout: WorkspaceLayout = { active: 0, tabs: [
  {kind:'module',module:'hosts'},
  {kind:'terminal',direction:'horizontal',panes:[{host_id:null,docker:null},{host_id:null,docker:null}]},
  {kind:'terminal',direction:'vertical',panes:[{host_id:'web-01',docker:{container:'web-demo',sudo:false}}]},
  {kind:'editor',endpoint_id:'local',path:'/etc/nginx.conf'},
  {kind:'desktop',desktop_id:'office'}, {kind:'mosaic',mosaic_id:'office'},
  {kind:'module',module:'system'}, {kind:'detail',host_id:'web-01'},
] };
async function seed(page: Page, value: WorkspaceLayout = layout, settings: Record<string, unknown> = {}) {
  await page.addInitScript(({value,settings}) => {
    if (!sessionStorage.getItem('session-test-seeded')) {
      sessionStorage.setItem('session-test-seeded','1'); sessionStorage.setItem('kiitos-mock-session',JSON.stringify(value));
      sessionStorage.setItem('kiitos-mock-settings',JSON.stringify({ language:'es', ...settings }));
    }
  }, { value, settings });
}
async function start(page: Page, extra = '') { await page.goto(`/?scenario=workspace&sessionRestore=1${extra}#/hosts`); await expect(page.locator('.app-shell')).toBeVisible(); }
async function calls(page: Page, names: string[]) { return page.evaluate(names => ((window as unknown as {__kiitosMockCalls:{command:string}[]}).__kiitosMockCalls || []).filter(c=>names.includes(c.command)).map(c=>c.command), names); }
async function persisted(page: Page) { return page.evaluate(()=>JSON.parse(sessionStorage.getItem('kiitos-mock-session') || 'null') as WorkspaceLayout | null); }
async function palette(page: Page, query: string) { await page.keyboard.press('Control+k'); await page.getByRole('combobox').fill(query); await page.keyboard.press('Enter'); }
async function unlock(page: Page) { await page.getByLabel('Contraseña maestra',{exact:true}).fill(master); await page.getByRole('button',{name:'Desbloquear',exact:true}).click(); }

test('restores lazily, connects every split pane on first activation, and can close or reorder unopened tabs', async ({page}) => {
  await seed(page); await start(page);
  const dialog = page.getByRole('dialog',{name:dialogName});
  await expect(dialog).toContainText('8 pestañas'); await expect(dialog).toContainText('2 servidores');
  await expect(dialog.getByRole('button',{name:'Restaurar',exact:true})).toBeFocused();
  await dialog.getByRole('button',{name:'Restaurar',exact:true}).click();
  await expect(page.getByRole('tab')).toHaveCount(8);
  expect(await calls(page,['terminal_open_local','terminal_open_ssh','docker_exec_open','editor_open','vnc_open','system_units'])).toEqual([]);
  await expect(page.locator('.terminal-view')).toHaveCount(0);
  // Closing an unmounted editor has no unsaved prompt and causes no read.
  await page.getByRole('button',{name:'Cerrar pestaña nginx.conf',exact:true}).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
  const source=page.locator('.workspace-tab').filter({has:page.getByRole('tab',{name:'Sistema',exact:true})});
  await source.dragTo(page.locator('.workspace-tab').first());
  await expect(page.getByRole('tab').first()).toHaveText('Sistema');
  expect(await calls(page,['editor_open','system_units'])).toEqual([]);
  await page.getByRole('tab',{name:'Terminal local',exact:true}).click();
  await expect(page.locator('.terminal-pane')).toHaveCount(2); await expect.poll(()=>calls(page,['terminal_open_local'])).toHaveLength(2);
  await expect(page.locator('.terminal-panes')).toHaveClass(/horizontal/); await expect(page.locator('.terminal-pane.broadcast')).toHaveCount(0);
  await page.getByRole('tab',{name:'Hosts',exact:true}).click(); await page.getByRole('tab',{name:'Terminal local',exact:true}).click();
  expect(await calls(page,['terminal_open_local'])).toHaveLength(2);
  await page.getByRole('button',{name:'Bloquear bóveda',exact:true}).click(); await expect(page.locator('.module-rail')).toBeHidden();
  await unlock(page); await expect(page.getByRole('dialog',{name:dialogName})).toHaveCount(0);
  await page.getByRole('button',{name:'Cerrar pestaña Terminal local',exact:true}).click(); await expect(page.locator('.terminal-pane')).toHaveCount(0);
});

test('reload before answering and dismissal preserve the last session; explicit fresh start persists', async ({page}) => {
  await seed(page); await start(page); await expect(page.getByRole('dialog',{name:dialogName})).toBeVisible();
  await page.reload(); await expect(page.getByRole('dialog',{name:dialogName})).toBeVisible(); expect(await persisted(page)).toEqual(layout);
  await page.keyboard.press('Escape'); await expect(page.getByRole('dialog')).toHaveCount(0); await expect(page.getByRole('tab')).toHaveCount(1);
  await page.getByRole('button',{name:'Bloquear bóveda',exact:true}).click(); await unlock(page);
  await expect(page.getByRole('dialog',{name:dialogName})).toHaveCount(0); expect(await persisted(page)).toEqual(layout);
  await page.reload(); await expect(page.getByRole('dialog',{name:dialogName})).toBeVisible();
  await page.getByRole('dialog').getByRole('button',{name:'Cerrar',exact:true}).click();
  await page.getByRole('button',{name:'Llaves',exact:true}).first().click();
  await expect.poll(async()=> (await persisted(page))?.tabs).toEqual([{kind:'module',module:'hosts'},{kind:'module',module:'keys'}]);
  await page.reload(); await expect(page.getByRole('dialog',{name:dialogName})).toBeVisible();
  await page.getByRole('button',{name:'Empezar de cero',exact:true}).click();
  await expect.poll(()=>persisted(page)).toEqual({tabs:[{kind:'module',module:'hosts'}],active:0});
  await page.reload(); await expect(page.getByRole('heading',{name:'Hosts',level:1,exact:true})).toBeVisible(); await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('restores order and saved active terminal after unexpected reload, without retaining broadcast', async ({page}) => {
  await seed(page,{active:1,tabs:[layout.tabs[0]!,layout.tabs[1]!]}); await start(page);
  await page.getByRole('button',{name:'Restaurar',exact:true}).click(); await expect(page.getByRole('tab',{name:'Terminal local',exact:true})).toHaveAttribute('aria-selected','true');
  await expect(page.locator('.terminal-pane')).toHaveCount(2);
  await page.getByRole('button',{name:'Broadcast',exact:true}).click(); await expect(page.locator('.terminal-pane.broadcast')).toHaveCount(2);
  // Reordering persists and must not change the active identity.
  await page.locator('.workspace-tab').last().dragTo(page.locator('.workspace-tab').first());
  await expect.poll(async()=> (await persisted(page))?.active).toBe(0);
  await page.reload(); await page.getByRole('button',{name:'Restaurar',exact:true}).click();
  await expect(page.getByRole('tab').first()).toHaveText('Terminal local'); await expect(page.getByRole('tab').first()).toHaveAttribute('aria-selected','true');
  await expect(page.locator('.terminal-pane')).toHaveCount(2); await expect(page.locator('.terminal-pane.broadcast')).toHaveCount(0);
});

test('skips deleted hosts, missing objects and disabled modules, keeping surviving panes', async ({page}) => {
  const value: WorkspaceLayout = { active:2, tabs:[{kind:'module',module:'hosts'},{kind:'module',module:'docker'},{kind:'detail',host_id:'web-02'},{kind:'editor',endpoint_id:'web-02',path:'/etc/config'}, {kind:'desktop',desktop_id:'deleted'},{kind:'mosaic',mosaic_id:'deleted'},{kind:'module',module:'future'}, {kind:'terminal',direction:'vertical',panes:[{host_id:'web-02',docker:null},{host_id:null,docker:null}]}] };
  await seed(page,value,{disabled_modules:['docker']});
  await page.addInitScript(()=>sessionStorage.setItem('kiitos-mock-deleted-hosts',JSON.stringify(['web-02'])));
  await start(page); await page.getByRole('button',{name:'Restaurar',exact:true}).click();
  await expect(page.getByRole('tab')).toHaveCount(2); await expect(page.getByRole('status').filter({hasText:'Se omitieron 6 pestañas'})).toBeVisible();
  await page.getByRole('tab',{name:'Terminal local',exact:true}).click(); await expect(page.locator('.terminal-pane')).toHaveCount(1);
});

test('workspace palette and sidebar save, replace, rename, update, append twice, persist and delete', async ({page}) => {
  await start(page); await page.getByRole('button',{name:'Llaves',exact:true}).first().click();
  await palette(page,'Guardar espacio de trabajo'); const dialog=page.getByRole('dialog');
  await dialog.getByLabel('Nombre del espacio',{exact:true}).fill('Producción'); await dialog.getByRole('button',{name:'Guardar',exact:true}).click(); await expect(dialog).toHaveCount(0);
  await palette(page,'Guardar espacio de trabajo'); await dialog.getByLabel('Nombre del espacio',{exact:true}).fill('producción'); await dialog.getByRole('button',{name:'Guardar',exact:true}).click();
  await expect(dialog).toHaveAccessibleName('Reemplazar espacio «Producción»'); await dialog.getByRole('button',{name:'Reemplazar',exact:true}).click(); await expect(dialog).toHaveCount(0);
  await page.getByRole('button',{name:'Hosts',exact:true}).first().click();
  await page.getByText('···',{exact:true}).click(); await page.getByRole('button',{name:'Renombrar espacio',exact:true}).click();
  await dialog.getByLabel('Nombre del espacio',{exact:true}).fill('Operaciones'); await dialog.getByRole('button',{name:'Guardar',exact:true}).click();
  await expect(page.getByRole('button',{name:'Abrir espacio: Operaciones',exact:true})).toBeVisible();
  await page.getByRole('button',{name:'Terminal local',exact:true}).click(); await expect(page.locator('.terminal-pane')).toHaveCount(1);
  await page.getByRole('tab',{name:'Hosts',exact:true}).click(); await page.getByText('···',{exact:true}).click();
  await page.getByRole('button',{name:'Actualizar con las pestañas actuales',exact:true}).click(); await dialog.getByRole('button',{name:'Actualizar con las pestañas actuales',exact:true}).click();
  await page.getByRole('button',{name:'Abrir espacio: Operaciones',exact:true}).click(); await expect(page.getByRole('tab')).toHaveCount(4); await expect(page.getByRole('tab').last()).toHaveAttribute('aria-selected','true');
  await palette(page,'Abrir espacio: Operaciones'); await expect(page.getByRole('tab')).toHaveCount(5);
  await page.reload(); await page.getByRole('button',{name:'Empezar de cero',exact:true}).click();
  await expect(page.getByRole('button',{name:'Abrir espacio: Operaciones',exact:true})).toBeVisible();
  await page.getByText('···',{exact:true}).click(); await page.getByRole('button',{name:'Borrar',exact:true}).first().click();
  await expect(dialog).toHaveAccessibleName('Borrar espacio «Operaciones»'); await dialog.getByRole('button',{name:'Cancelar',exact:true}).click();
  // The menu closes with its action, on Escape and on a click elsewhere.
  const menu=page.locator('.workspace-menu[open]'); await expect(menu).toHaveCount(0);
  await page.getByText('···',{exact:true}).click(); await expect(menu).toHaveCount(1); await page.keyboard.press('Escape'); await expect(menu).toHaveCount(0);
  await page.getByText('···',{exact:true}).click(); await page.getByRole('heading',{name:'Hosts',exact:true,level:1}).click(); await expect(menu).toHaveCount(0);
  await page.getByText('···',{exact:true}).click();
  await page.getByRole('button',{name:'Borrar',exact:true}).first().click(); await dialog.getByRole('button',{name:'Borrar',exact:true}).click();
  await expect(page.getByRole('button',{name:'Abrir espacio: Operaciones',exact:true})).toHaveCount(0);
});

test('same-name workspaces from a merged backup are updated and deleted on their own', async ({page}) => {
  await page.addInitScript(() => {
    if (sessionStorage.getItem('kiitos-mock-workspaces')) return;
    const one = (id: string, module: string) => ({ id, name: 'Producción', created_at: 0, updated_at: 0, layout: { active: 0, tabs: [{ kind: 'module', module }] } });
    sessionStorage.setItem('kiitos-mock-workspaces', JSON.stringify([one('a','keys'), one('b','sftp')]));
  });
  await start(page); const dialog=page.getByRole('dialog'), menu=page.getByText('···',{exact:true});
  const stored=()=>page.evaluate(()=>(JSON.parse(sessionStorage.getItem('kiitos-mock-workspaces')!) as {id:string;layout:WorkspaceLayout}[]).map(w=>[w.id,w.layout.tabs[0]!.kind==='module'&&w.layout.tabs[0]!.module]));
  await menu.nth(1).click(); await page.locator('.workspace-menu[open]').getByRole('button',{name:'Actualizar con las pestañas actuales',exact:true}).click();
  await dialog.getByRole('button',{name:'Actualizar con las pestañas actuales',exact:true}).click(); await expect(dialog).toHaveCount(0);
  expect(await stored()).toEqual([['a','keys'],['b','hosts']]);
  await menu.nth(1).click(); await page.locator('.workspace-menu[open]').getByRole('button',{name:'Borrar',exact:true}).click();
  await dialog.getByRole('button',{name:'Borrar',exact:true}).click(); await expect(dialog).toHaveCount(0);
  expect(await stored()).toEqual([['a','keys']]);
});

test('failed session saves notify once while tabs remain usable', async ({page}) => {
  await start(page,'&failSessionSave=1'); await page.getByRole('button',{name:'Llaves',exact:true}).first().click();
  await expect(page.getByRole('alert')).toContainText('No se pudo guardar la sesión');
  await page.getByRole('button',{name:'Ajustes',exact:true}).first().click();
  await expect.poll(()=>calls(page,['session_save'])).toHaveLength(2); await expect(page.getByRole('alert')).toHaveCount(1);
});

for (const language of ['es','en']) for (const theme of ['dark','light']) for (const viewport of [{width:1440,height:900},{width:1100,height:720},{width:390,height:844}]) {
  test(`session UI ${language} ${theme} ${viewport.width}`, async ({page}) => {
    await page.setViewportSize(viewport); await page.emulateMedia({colorScheme:theme==='dark'?'dark':'light'});
    const errors:string[]=[], failed:string[]=[]; page.on('pageerror',e=>errors.push(e.message)); page.on('console',m=>{if(m.type()==='error')errors.push(m.text());}); page.on('requestfailed',r=>failed.push(r.url())); page.on('response',r=>{if(r.status()>=400)failed.push(`${r.status()} ${r.url()}`);});
    await seed(page,layout,{language,theme}); await start(page);
    const restore=language==='es'?'Restaurar':'Restore'; const dialog=page.getByRole('dialog',{name:language==='es'?dialogName:'Restore the previous session?'});
    await expect(dialog).toBeVisible(); await expect(dialog.getByRole('button',{name:restore,exact:true})).toBeFocused();
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true);
    const dir=resolve('../dev/evidence/session'); mkdirSync(dir,{recursive:true});
    await page.screenshot({path:resolve(dir,`restore-${language}-${theme}-${viewport.width}.png`)});
    await page.keyboard.press('Enter'); await expect(dialog).toHaveCount(0); await expect(page.getByRole('tab')).toHaveCount(8);
    await palette(page,language==='es'?'Guardar espacio de trabajo':'Save workspace');
    await page.getByRole('dialog').getByLabel(language==='es'?'Nombre del espacio':'Workspace name',{exact:true}).fill('Producción · Production');
    await page.getByRole('dialog').getByRole('button',{name:language==='es'?'Guardar':'Save',exact:true}).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    expect(await page.locator('.saved-workspaces').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true);
    if(viewport.width===390) {
      await page.screenshot({path:resolve(dir,`sidebar-${language}-${theme}-${viewport.width}.png`)});
      await page.getByRole('button',{name:language==='es'?'Plegar barra lateral':'Collapse sidebar',exact:true}).click();
    }
    await page.screenshot({path:resolve(dir,`workspace-${language}-${theme}-${viewport.width}.png`)});
    expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true); expect(errors).toEqual([]); expect(failed).toEqual([]);
  });
}

test('asks after master-password unlock, gives credential prompts priority and does not ask on unlock again', async ({page}) => {
  const value: WorkspaceLayout={active:1,tabs:[{kind:'module',module:'hosts'},{kind:'terminal',direction:'vertical',panes:[{host_id:'web-01',docker:null}]}]};
  await seed(page,value);
  await page.goto('/?scenario=locked&sessionRestore=1#/hosts'); await expect(page.getByRole('heading',{name:'Desbloquea tu bóveda',exact:true})).toBeVisible();
  expect(await calls(page,['session_last'])).toEqual([]); await unlock(page);
  await expect(page.getByRole('dialog',{name:dialogName})).toBeVisible();
  await page.keyboard.press('Control+k'); await expect(page.getByRole('dialog')).toHaveCount(1);
  await page.getByRole('button',{name:'Restaurar',exact:true}).click();
  await expect(page.getByRole('dialog',{name:'Verifica la identidad del servidor'})).toBeVisible(); await expect(page.getByRole('dialog')).toHaveCount(1);
  await page.getByRole('button',{name:'Confiar siempre',exact:true}).click();
  await page.getByRole('dialog').getByLabel('Contraseña de SSH',{exact:true}).fill('ficticia'); await page.getByRole('button',{name:'Conectar',exact:true}).click();
  await expect(page.locator('.terminal-state')).toHaveCount(0);
  await page.getByRole('button',{name:'Bloquear bóveda',exact:true}).click(); await unlock(page);
  await expect(page.getByRole('dialog',{name:dialogName})).toHaveCount(0); expect(await calls(page,['session_last'])).toHaveLength(1);
});
