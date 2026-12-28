import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
const fixture = '/?scenario=workspace#/docker';
const article = (page: Page, name: string) => page.getByRole('article', { name, exact: true });
async function start(page: Page) { await page.goto(fixture); await expect(article(page, 'tienda-web-1')).toBeVisible(); await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click(); }
async function confirm(page: Page, title: string) { const dialog = page.getByRole('dialog', { name: title, exact: true }); await expect(dialog).toBeVisible(); await dialog.getByRole('button', { name: 'Confirmar', exact: true }).click(); await expect(dialog).toHaveCount(0); }
async function observeCommands(page: Page) {
  await page.evaluate(() => {
    const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> }; dockerCommands: string[] };
    runtime.dockerCommands = []; const invoke = runtime.__TAURI_INTERNALS__.invoke;
    runtime.__TAURI_INTERNALS__.invoke = (cmd, args) => { runtime.dockerCommands.push(cmd); return invoke(cmd, args); };
  });
}
const observed = (page: Page) => page.evaluate(() => (window as unknown as { dockerCommands: string[] }).dockerCommands);
async function update(page: Page) { await page.getByRole('button', { name: 'Actualizar (pull + up -d)', exact: true }).click(); const dialog = page.getByRole('dialog', { name: 'Actualizar proyecto tienda', exact: true }); await expect(dialog).toContainText('/srv/tienda'); await expect(dialog).toContainText('/srv/tienda/compose.prod.yaml'); await confirm(page, 'Actualizar proyecto tienda'); }
test('groups Compose and standalone containers, filters by text and running state, remembers host', async ({ page }) => {
  await start(page); await expect(page.getByRole('region', { name: 'tienda', exact: true })).toBeVisible(); await expect(page.getByRole('region', { name: 'Sin proyecto', exact: true })).toHaveCount(1);
  await expect(page.locator('.docker-container')).toHaveCount(6); await expect(article(page, 'worker-pausado')).toContainText('Pausado');
  const search = page.getByRole('textbox', { name: 'Filtrar contenedores, imágenes o proyectos' });
  await search.fill('TIENDA api'); await expect(page.locator('.docker-container')).toHaveCount(1); await expect(article(page, 'tienda-api-1')).toBeVisible();
  await search.fill(''); await page.getByRole('checkbox', { name: 'Solo en ejecución' }).check(); await expect(page.locator('.docker-container')).toHaveCount(3);
  await search.fill('no existe'); await expect(page.getByText('No hay contenedores que coincidan con los filtros.', { exact: true })).toBeVisible();
  await page.getByRole('combobox', { name: 'Host de Docker' }).selectOption('api-01'); await page.getByRole('button', { name: 'Hosts', exact: true }).first().click(); await page.getByRole('tab', { name: 'Docker', exact: true }).click(); await expect(page.getByRole('combobox', { name: 'Host de Docker' })).toHaveValue('api-01');
  await expect(page.locator('.docker-view button').filter({ hasText: /prune|down|borrar|eliminar/i })).toHaveCount(0);
});

test('container start, stop and restart require confirmation and refresh state', async ({ page }) => {
  await start(page); let row = article(page, 'tienda-db-1');
  await row.getByRole('button', { name: 'Iniciar', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Cancelar', exact: true }).click(); await expect(row).toContainText('Detenido');
  for (const [action, state] of [['Iniciar', 'En ejecución'], ['Reiniciar', 'En ejecución'], ['Detener', 'Detenido']]) {
    row = article(page, 'tienda-db-1'); await row.getByRole('button', { name: action, exact: true }).click(); await confirm(page, `${action} contenedor tienda-db-1`); await expect(row.locator('.docker-state')).toHaveText(state!);
  }
});

test('project actions include services hidden by filters and record Docker audit entries', async ({ page }) => {
  await start(page); const search = page.getByRole('textbox', { name: 'Filtrar contenedores, imágenes o proyectos' }); await search.fill('tienda-web');
  for (const [action, state] of [['Detener', 'Detenido'], ['Iniciar', 'En ejecución'], ['Reiniciar', 'En ejecución']]) {
    await page.getByRole('button', { name: `${action} proyecto tienda`, exact: true }).click(); await expect(page.getByRole('dialog')).toContainText('ocultos por los filtros'); await confirm(page, `${action} proyecto tienda`);
    await search.fill('tienda'); await expect(page.locator('.docker-group').first().locator('.docker-state')).toHaveText([state!, state!, state!]); await search.fill('tienda-web');
  }
  const entries = await page.evaluate(async () => {
    const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<{ target: string; action: string; ok: boolean }[]> } };
    return runtime.__TAURI_INTERNALS__.invoke('audit_list', { filter: { host_id: 'web-01', module: 'docker', ok: null, text: 'tienda', limit: 100 } });
  });
  expect(entries.map(row => row.action).sort()).toEqual(['compose_restart', 'compose_start', 'compose_stop']);
  expect(entries.every(row => row.ok && row.target === 'tienda')).toBe(true);
});

test('Compose update streams output, completes and can be stopped with confirmation', async ({ page }) => {
  await start(page); await update(page);
  const output = page.getByRole('region', { name: 'Salida de actualización · tienda', exact: true }); await expect(output).toContainText('Descargando imágenes…');
  await expect(output.getByRole('status')).toContainText('Actualización completada'); await expect(output).toContainText('Código de salida: 0');
  await page.getByRole('button', { name: 'Cerrar salida', exact: true }).click(); await update(page); await expect(output).toContainText('Descargando imágenes…');
  await output.getByRole('button', { name: 'Detener actualización', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Detener actualización', exact: true }).click(); await expect(output.getByRole('status')).toHaveText('Actualización detenida');
});

test('Docker logs reuse the live viewer and closing it stops the stream', async ({ page }) => {
  await page.clock.install(); await start(page); await observeCommands(page); await article(page, 'tienda-web-1').getByRole('button', { name: 'Ver logs', exact: true }).click();
  const viewer = page.getByRole('region', { name: 'Logs en vivo', exact: true }); await expect(viewer.locator('.log-line').first()).toContainText('Mensaje ficticio');
  await viewer.getByRole('button', { name: 'Pausar', exact: true }).click(); await expect(viewer).toContainText('Vista pausada');
  await page.clock.runFor(5100); expect((await observed(page)).filter(cmd => cmd === 'log_stream_start')).toHaveLength(1);
  await page.getByRole('button', { name: 'Cerrar logs', exact: true }).click(); await expect(viewer).toHaveCount(0); expect(await observed(page)).toContain('log_stream_stop');
});

test('Docker shell opens a terminal tab and reconnects into the container', async ({ page }) => {
  await start(page); await observeCommands(page); await article(page, 'tienda-web-1').getByRole('button', { name: 'Abrir shell', exact: true }).click();
  await expect(page.getByRole('tab', { name: 'Docker · tienda-web-1', exact: true })).toHaveAttribute('aria-selected', 'true'); await expect(page.locator('.xterm-screen')).toContainText('Docker · tienda-web-1');
  const input = page.locator('.terminal-pane:visible textarea'); await input.press('e'); await input.press('x'); await input.press('i'); await input.press('t'); await input.press('Enter');
  await page.getByRole('button', { name: 'Reconectar', exact: true }).click(); await expect(page.locator('.xterm-screen')).toContainText('Docker · tienda-web-1'); await expect(page.getByRole('button', { name: 'Reconectar', exact: true })).toHaveCount(0);
  expect((await observed(page)).filter(cmd => cmd === 'terminal_open_docker')).toHaveLength(2); expect(await observed(page)).not.toContain('terminal_open_ssh');
});

test('host without Docker and sudo host show actionable Spanish flows and remember access per host', async ({ page }) => {
  await start(page); const host = page.getByRole('combobox', { name: 'Host de Docker' });
  await host.selectOption('db-02'); await expect(page.getByRole('heading', { name: 'Docker no está instalado', exact: true })).toBeVisible();
  await host.selectOption('web-02'); await expect(page.getByRole('heading', { name: 'El usuario SSH no tiene acceso a Docker', exact: true })).toBeVisible(); await page.getByRole('button', { name: 'Usar sudo', exact: true }).click();
  const prompt = page.getByRole('dialog', { name: 'Permisos de administrador', exact: true }); await prompt.getByLabel('Contraseña sudo', { exact: true }).fill('incorrecta-ficticia'); await prompt.getByRole('button', { name: 'Continuar', exact: true }).click(); await expect(prompt.getByRole('alert')).toBeVisible();
  await prompt.getByLabel('Contraseña sudo', { exact: true }).fill(['Ficticia', 'Sudo', '2026'].join('-')); await prompt.getByRole('button', { name: 'Continuar', exact: true }).click(); await expect(article(page, 'tienda-web-1')).toBeVisible(); await expect(page.locator('.docker-summary')).toContainText('Acceso con sudo');
  await article(page, 'tienda-web-1').getByRole('button', { name: 'Abrir shell', exact: true }).click(); await expect(page.getByRole('alert')).toContainText('La shell necesita acceso a Docker sin contraseña sudo.');
  await page.getByRole('tab', { name: 'Docker', exact: true }).click(); await expect(host).toHaveValue('web-02'); await expect(prompt).toHaveCount(0); await expect(page.locator('.docker-summary')).toContainText('Acceso con sudo');
  await article(page, 'tienda-web-1').getByRole('button', { name: 'Detener', exact: true }).click(); await confirm(page, 'Detener contenedor tienda-web-1'); await expect(article(page, 'tienda-web-1').locator('.docker-state')).toHaveText('Detenido');
  await update(page); await expect(page.locator('.docker-output')).toContainText('Actualización completada'); await expect(prompt).toHaveCount(0);
});

test('stats stop when another module is active and resume on return', async ({ page }) => {
  await page.clock.install(); await start(page);
  await page.evaluate(() => {
    const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> }; dockerSamples: number };
    runtime.dockerSamples = 0; const invoke = runtime.__TAURI_INTERNALS__.invoke;
    runtime.__TAURI_INTERNALS__.invoke = (cmd, args) => { if (cmd === 'docker_stats') runtime.dockerSamples++; return invoke(cmd, args); };
  });
  const count = () => page.evaluate(() => (window as unknown as { dockerSamples: number }).dockerSamples);
  await page.clock.runFor(5100); expect(await count()).toBeGreaterThan(0);
  await page.getByRole('button', { name: 'Hosts', exact: true }).first().click(); const baseline = await count(); await page.clock.runFor(15000); expect(await count()).toBe(baseline);
  await page.getByRole('tab', { name: 'Docker', exact: true }).click(); await expect.poll(count).toBeGreaterThan(baseline);
});

for (const [theme, width, height] of [['dark', 1440, 900], ['light', 1440, 900], ['dark', 768, 1024], ['light', 768, 1024]] as const) {
  test(`Docker layout ${theme} ${width} has no errors or overflow`, async ({ page }) => {
    const errors: string[] = [], failures: string[] = [];
    page.on('pageerror', e => errors.push(e.message)); page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); }); page.on('requestfailed', r => { if (r.failure()?.errorText !== 'net::ERR_ABORTED') failures.push(r.url()); }); page.on('response', r => { if (r.status() >= 400) failures.push(`${r.status()} ${r.url()}`); });
    await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme }); await start(page);
    await expect(article(page, 'tienda-web-1').locator('.docker-metric-label').first()).toContainText('%');
    await page.screenshot({ path: resolve(`../dev/evidence/docker-${theme}-${width}.png`), animations: 'disabled' });
    expect(await page.locator('.docker-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    await page.getByRole('button', { name: 'Actualizar (pull + up -d)', exact: true }).click(); await expect(page.getByRole('dialog')).toBeVisible(); await page.getByRole('dialog').getByRole('button', { name: 'Cancelar', exact: true }).click();
    expect(errors).toEqual([]); expect(failures).toEqual([]);
  });
}

for (const destination of ['module', 'shell'] as const) {
  test(`Compose update survives ${destination} navigation and keeps output until explicit audited stop`, async ({ page }) => {
    await page.clock.install(); await start(page); await observeCommands(page); await update(page);
    const output = page.getByRole('region', { name: 'Salida de actualización · tienda', exact: true });
    await page.clock.runFor(600); await expect(output).toContainText('Descargando imágenes…');
    await expect(page.getByRole('combobox', { name: 'Host de Docker' })).toBeDisabled();
    await page.getByRole('button', { name: 'Expandir barra lateral', exact: true }).click();
    const sidebar = page.getByRole('complementary');
    await expect(sidebar.getByRole('button', { name: 'web-02', exact: true })).toBeDisabled();
    if (destination === 'module') await page.getByRole('button', { name: 'Hosts', exact: true }).first().click();
    else { await article(page, 'tienda-web-1').getByRole('button', { name: 'Abrir shell', exact: true }).click(); await expect(page.getByRole('tab', { name: 'Docker · tienda-web-1', exact: true })).toHaveAttribute('aria-selected', 'true'); }
    await page.clock.runFor(600); expect(await observed(page)).not.toContain('log_stream_stop');
    await page.getByRole('tab', { name: 'Docker', exact: true }).click();
    await expect(output.getByRole('status')).toHaveText('Actualización en curso'); await expect(output).toContainText('Descargando imágenes…'); await expect(output).toContainText('web Pulled');
    await output.getByRole('button', { name: 'Detener actualización', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: '¿Detener la actualización de tienda?', exact: true });
    await dialog.getByRole('button', { name: 'Detener actualización', exact: true }).focus(); await page.keyboard.press('Enter');
    await expect(output.getByRole('status')).toHaveText('Actualización detenida');
    expect((await observed(page)).filter(cmd => cmd === 'log_stream_stop')).toHaveLength(1);
    const cancelled = await page.evaluate(() => (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<{ detail: string }[]> } }).__TAURI_INTERNALS__.invoke('audit_list', { filter: { host_id: 'web-01', module: 'docker', ok: false, text: 'tienda', limit: 100 } }));
    expect(cancelled.map(row => row.detail)).toEqual(['cancelled by the user']);
    await expect(sidebar.getByRole('button', { name: 'web-02', exact: true })).toBeEnabled();
  });
}
test('Compose update finishes while away and returning preserves final output and exit code', async ({ page }) => {
  await page.clock.install(); await start(page); await observeCommands(page); await update(page); await page.clock.runFor(600);
  await page.getByRole('button', { name: 'Hosts', exact: true }).first().click(); await page.clock.runFor(5000);
  expect(await observed(page)).not.toContain('log_stream_stop'); await page.getByRole('tab', { name: 'Docker', exact: true }).click();
  const output = page.locator('.docker-output'); await expect(output).toContainText('Actualización completada'); await expect(output).toContainText('Código de salida: 0'); await expect(output).toContainText('Descargando imágenes…'); await expect(output).toContainText('Actualización finalizada');
});
