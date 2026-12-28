import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
import { visualViolations } from './visual-system';

const modules = ['Llaves', 'SFTP', 'Docker', 'Sistema', 'Minecraft', 'Escritorios', 'Monitoreo', 'Zabbix', 'Automatizaciones'];
const evidence = resolve('../dev/evidence/modules');
async function settings(page: Page) {
  await page.locator('.module-rail').getByRole('button', { name: 'Ajustes', exact: true }).click();
  await page.locator('.context-sidebar').getByRole('button', { name: 'Módulos', exact: true }).click();
  await expect(page.locator('.module-setting')).toHaveCount(9);
}
async function save(page: Page) {
  await page.getByRole('button', { name: 'Guardar ajustes', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Guardar ajustes', exact: true })).toBeEnabled();
  await expect(page.locator('.toast.error')).toHaveCount(0);
}
async function open(page: Page, module = 'settings') {
  await page.goto(`/?scenario=workspace&editorFixtures=1#/${module}`);
  await expect(page.locator('.app-shell')).toBeVisible();
}
async function calls(page: Page) {
  return page.evaluate(() => (window as unknown as { __kiitosMockCalls: { command: string }[] }).__kiitosMockCalls.map(call => call.command));
}
async function screenshot(page: Page, name: string) {
  await page.locator('.toast:not(.error) button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click()));
  await page.screenshot({ path: resolve(evidence, `${name}.png`), animations: 'disabled' });
}

test('disable every optional module, preserve unsaved editor and terminal, close module/VNC tabs, reload and enable again', async ({ page }) => {
  await open(page, 'sftp');
  await page.getByRole('region', { name: 'Panel derecho' }).getByRole('button', { name: 'config.json', exact: true }).dblclick();
  const editor = page.locator('.editor-view:visible .cm-content').first();
  await editor.click(); await page.keyboard.press('ControlOrMeta+a'); await page.keyboard.insertText('{"conservar":"sin guardar"}\n');
  await expect(page.locator('.editor-view:visible .editor-status')).toContainText('Cambios sin guardar');
  await page.getByRole('button', { name: 'Terminal local', exact: true }).click();
  await expect(page.locator('.terminal-pane')).toBeVisible();
  await page.locator('.module-rail').getByRole('button', { name: 'Escritorios', exact: true }).click();
  await page.getByTestId('desktop-office').getByRole('button', { name: 'Abrir escritorio', exact: true }).click();
  await expect(page.getByTestId('vnc-screen-office').getByRole('status')).toHaveText('Conectado');
  await page.getByRole('tab', { name: 'Escritorios', exact: true }).click();
  await page.locator('.context-sidebar').getByRole('button', { name: /^Mosaicos/ }).click();
  await page.getByTestId('mosaic-office').getByRole('button', { name: 'Abrir mosaico', exact: true }).click();
  await expect(page.locator('.vnc-status.connected')).toHaveCount(2);
  // Create the other module tabs through the same navigation entry used by the rail.
  await page.evaluate(async () => {
    const path = '/src/stores/workspace.ts'; const { useWorkspace } = await import(path); const s = useWorkspace();
    for (const kind of ['keys', 'docker', 'system', 'minecraft', 'monitoring', 'zabbix', 'automations']) s.go(kind);
  });
  await settings(page);
  for (const module of modules) await page.getByRole('checkbox', { name: module, exact: true }).uncheck();
  await save(page);
  await expect(page.getByRole('tab', { name: 'Ajustes', exact: true })).toHaveAttribute('aria-selected', 'true');
  for (const module of modules) {
    await expect(page.locator('.module-rail').getByRole('button', { name: module, exact: true })).toHaveCount(0);
    await expect(page.getByRole('tab', { name: module, exact: true })).toHaveCount(0);
  }
  await expect(page.getByRole('tab', { name: 'Oficina · VPN', exact: true })).toHaveCount(0);
  await expect(page.getByRole('tab', { name: 'Oficina', exact: true })).toHaveCount(0);
  await expect(page.getByRole('tab', { name: 'Terminal local', exact: true })).toHaveCount(1);
  await page.getByRole('tab', { name: /config.json/ }).click();
  await expect(page.locator('.editor-view:visible .cm-content')).toContainText('sin guardar');
  await expect(page.locator('.editor-view:visible .editor-status')).toContainText('Cambios sin guardar');
  await page.keyboard.press('ControlOrMeta+k');
  for (const module of modules) await expect(page.getByRole('option', { name: `Abrir ${module}`, exact: true })).toHaveCount(0);
  await page.keyboard.press('Escape');
  page.once('dialog', dialog => dialog.accept()); await page.reload();
  await expect(page.locator('.module-rail button')).toHaveCount(2);
  await page.evaluate(() => { window.location.hash = '/monitoring'; });
  await expect(page.locator('.hosts-layout')).toBeVisible(); await expect(page).toHaveURL(/#\/hosts$/);
  await settings(page);
  for (const module of modules) { await expect(page.getByRole('checkbox', { name: module, exact: true })).not.toBeChecked(); await page.getByRole('checkbox', { name: module, exact: true }).check(); }
  await save(page);
  for (const module of modules) await expect(page.locator('.module-rail').getByRole('button', { name: module, exact: true })).toBeVisible();
  await page.locator('.module-rail').getByRole('button', { name: 'Monitoreo', exact: true }).click();
  await expect(page.locator('.monitor-list tbody tr')).toHaveCount(7);
});

test('disabled Zabbix and monitoring make no IPC calls across two refresh cycles; host detail parts and late events are isolated', async ({ page }) => {
  await page.clock.install(); await open(page); await settings(page);
  await page.getByRole('checkbox', { name: 'Zabbix', exact: true }).uncheck(); await save(page);
  await page.evaluate(async () => { const path = '/src/stores/workspace.ts'; const { useWorkspace } = await import(path); const s = useWorkspace(); s.detail(s.hosts[0]); });
  await expect(page.locator('.detail-section').getByRole('heading', { name: 'Monitoreo', exact: true })).toBeVisible();
  await expect(page.locator('.host-zabbix')).toHaveCount(0);
  const beforeZabbix = await calls(page);
  await page.clock.runFor(6500);
  const afterZabbix = await calls(page);
  expect(afterZabbix.filter(cmd => cmd.startsWith('zabbix_')).length).toBe(beforeZabbix.filter(cmd => cmd.startsWith('zabbix_')).length);
  expect(afterZabbix.filter(cmd => cmd === 'monitors_list').length).toBeGreaterThanOrEqual(beforeZabbix.filter(cmd => cmd === 'monitors_list').length + 2);
  await settings(page); await page.getByRole('checkbox', { name: 'Monitoreo', exact: true }).uncheck(); await save(page);
  await page.getByRole('tab', { name: 'web-01', exact: true }).click();
  await expect(page.locator('.detail-section').getByRole('heading', { name: 'Monitoreo', exact: true })).toHaveCount(0);
  const before = await calls(page); await page.clock.runFor(6500); const after = await calls(page);
  expect(after.filter(cmd => cmd === 'monitors_list').length).toBe(before.filter(cmd => cmd === 'monitors_list').length);
  expect(after.filter(cmd => cmd.startsWith('zabbix_')).length).toBe(before.filter(cmd => cmd.startsWith('zabbix_')).length);
  expect(after.filter(cmd => cmd === 'tunnels_status').length).toBeGreaterThanOrEqual(before.filter(cmd => cmd === 'tunnels_status').length + 2);
  const state = await page.evaluate(async () => {
    const path = '/src/stores/operations.ts'; const { useOperations } = await import(path); const o = useOperations();
    const apiPath = '/src/api/index.ts'; const { events } = await import(apiPath);
    // Use the actual event bridge so disabled subscriptions receive a late packet.
    const invoke = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke;
    await invoke('plugin:event|emit', { event: 'zabbix://problems', payload: { server_id: 'late', problems: [], server_name: 'late', ok: true, error: null, fetched_at: Date.now() } });
    return { monitors: o.monitors.length, problems: o.problems.length, bridge: !!events };
  });
  expect(state).toEqual({ monitors: 0, problems: 0, bridge: true });
  await expect(page.locator('.status-bar')).not.toContainText('problemas');
  await expect(page.locator('.status-bar')).not.toContainText('arriba');
  await settings(page); await page.getByRole('checkbox', { name: 'Zabbix', exact: true }).check(); await save(page);
  await page.getByRole('tab', { name: 'web-01', exact: true }).click();
  await expect(page.locator('.host-zabbix')).toBeVisible();
  await expect(page.locator('.detail-section').getByRole('heading', { name: 'Monitoreo', exact: true })).toHaveCount(0);
  await settings(page); await page.getByRole('checkbox', { name: 'Sistema', exact: true }).uncheck(); await page.getByRole('checkbox', { name: 'Monitoreo', exact: true }).check(); await save(page);
  await page.locator('.module-rail').getByRole('button', { name: 'Monitoreo', exact: true }).click();
  await page.clock.runFor(3000); await expect(page.locator('.monitor-list tbody tr')).toHaveCount(7);
  await expect(page.getByRole('button', { name: 'Ver registros', exact: true })).toHaveCount(0);
});

test('running transfers, Compose updates and automation runs block their controls until finished or cancelled', async ({ page }) => {
  await open(page); await page.clock.install();
  await page.evaluate(async () => {
    const path = '/src/api/index.ts'; const { sftp, automations } = await import(path);
    await sftp.transfer('local', ['/home/operador/proyecto/app.tar.gz'], 'web-01', '/var/www/app', 'overwrite');
    await automations.run('deploy-web', { servicio: 'nginx' });
    const dockerPath = '/src/stores/docker.ts'; const { useDocker } = await import(dockerPath);
    await useDocker().startUpdate({ hostId: 'web-01', project: 'web', directory: '/opt/web', files: [], sudo: false });
  });
  await settings(page);
  for (const module of ['SFTP', 'Docker', 'Automatizaciones']) await expect(page.getByRole('checkbox', { name: module, exact: true })).toBeDisabled();
  await expect(page.locator('.module-setting').filter({ hasText: 'SFTP' })).toContainText('transferencias');
  await expect(page.locator('.module-setting').filter({ hasText: 'Docker' })).toContainText('actualización');
  await expect(page.locator('.module-setting').filter({ hasText: 'Automatizaciones' })).toContainText('cancélalas');
  await screenshot(page, 'busy-guards');
  await page.clock.runFor(12000);
  for (const module of ['SFTP', 'Docker', 'Automatizaciones']) await expect(page.getByRole('checkbox', { name: module, exact: true })).toBeEnabled();
});

test('export offers saved disabled modules, exact selected sections including mosaics, counts without extra polling, and host hints', async ({ page }) => {
  await open(page, 'desktops'); await expect(page.getByTestId('desktop-office')).toBeVisible();
  await page.locator('.module-rail').getByRole('button', { name: 'Minecraft', exact: true }).click();
  await expect(page.locator('.minecraft-view')).toBeVisible();
  await settings(page);
  for (const module of ['Escritorios', 'Minecraft']) await page.getByRole('checkbox', { name: module, exact: true }).uncheck();
  await save(page); const before = await calls(page);
  await page.locator('.context-sidebar').getByRole('button', { name: 'Importar y exportar', exact: true }).click();
  const panel = page.locator('.export-panel'); await expect(panel.getByRole('checkbox')).toHaveCount(10);
  await expect(panel.locator('label').filter({ has: page.getByRole('checkbox', { name: 'Escritorios', exact: true }) })).toContainText('14');
  await expect(panel.locator('label').filter({ has: page.getByRole('checkbox', { name: 'Servidores de Minecraft', exact: true }) })).toContainText('3');
  const after = await calls(page);
  for (const command of ['vnc_list', 'vnc_mosaic_list', 'mc_list']) expect(after.filter(cmd => cmd === command).length).toBe(before.filter(cmd => cmd === command).length);
  await panel.getByRole('button', { name: 'Nada', exact: true }).click(); await expect(panel.getByRole('button', { name: 'Exportar', exact: true })).toBeDisabled();
  for (const section of ['Túneles', 'Monitores', 'Automatizaciones', 'Escritorios', 'Servidores de Minecraft']) {
    const checkbox = panel.getByRole('checkbox', { name: section, exact: true }); await checkbox.check(); await expect(panel.getByRole('note')).toContainText('deben existir en el destino'); await checkbox.uncheck();
  }
  await panel.getByRole('checkbox', { name: 'Escritorios', exact: true }).check();
  await panel.getByRole('checkbox', { name: 'Servidores de Minecraft', exact: true }).check();
  await panel.getByRole('button', { name: 'Exportar', exact: true }).click();
  const exported = await page.evaluate(() => (window as unknown as { __kiitosMockExport: { sections: Record<string, unknown[]> } }).__kiitosMockExport);
  expect(Object.keys(exported.sections).sort()).toEqual(['desktops', 'minecraft_servers', 'mosaics']);
  expect(exported.sections.desktops).toHaveLength(12); expect(exported.sections.mosaics).toHaveLength(2); expect(exported.sections.minecraft_servers).toHaveLength(3);
  await panel.getByRole('checkbox', { name: 'Hosts', exact: true }).check(); await expect(panel.getByRole('note')).toHaveCount(0);
  await panel.getByRole('button', { name: 'Todo', exact: true }).click(); await expect(panel.locator('input:checked')).toHaveCount(10);
});

for (const theme of ['dark', 'light'] as const) for (const [width, height] of [[1440, 900], [1100, 720], [768, 1024], [390, 844]]) {
  test(`modules and export fit ${theme} ${width}x${height} with keyboard controls and no runtime or network errors`, async ({ page }) => {
    const errors: string[] = [], failed: string[] = [];
    page.on('pageerror', error => errors.push(error.message)); page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
    page.on('requestfailed', request => failed.push(request.url())); page.on('response', response => { if (response.status() >= 400) failed.push(`${response.status()} ${response.url()}`); });
    await page.setViewportSize({ width: width!, height: height! }); await page.emulateMedia({ colorScheme: theme }); await open(page);
    if (width! < 768) await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click();
    if (width! < 768) await page.getByRole('combobox', { name: 'Sección de ajustes', exact: true }).selectOption('modules'); else await settings(page);
    await expect(page.locator('.module-setting')).toHaveCount(9);
    const checkbox = page.getByRole('checkbox', { name: 'Llaves', exact: true }); await checkbox.focus(); await page.keyboard.press('Space'); await expect(checkbox).not.toBeChecked(); await page.keyboard.press('Space');
    expect(await page.locator('.settings-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    expect(Object.values(await visualViolations(page)).flat()).toEqual([]); await screenshot(page, `settings-${theme}-${width}`);
    await page.getByRole('checkbox', { name: 'Automatizaciones', exact: true }).scrollIntoViewIfNeeded(); await screenshot(page, `settings-background-${theme}-${width}`);
    if (width! < 768) await page.getByRole('button', { name: 'Importar y exportar', exact: true }).click(); else await page.locator('.context-sidebar').getByRole('button', { name: 'Importar y exportar', exact: true }).click();
    const panel = page.locator('.export-panel'); await panel.getByRole('button', { name: 'Nada', exact: true }).scrollIntoViewIfNeeded();
    await panel.getByRole('button', { name: 'Nada', exact: true }).focus(); await page.keyboard.press('Enter');
    await panel.getByRole('checkbox', { name: 'Escritorios', exact: true }).check(); await expect(panel.getByRole('note')).toBeVisible();
    expect(await page.locator('.portable-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    expect(Object.values(await visualViolations(page)).flat()).toEqual([]); await screenshot(page, `export-${theme}-${width}`);
    expect(errors).toEqual([]); expect(failed).toEqual([]);
  });
}
