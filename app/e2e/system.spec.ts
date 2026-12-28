import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
const fixture = '/?scenario=workspace#/system';
const row = (page: Page, name: string) => page.getByTestId(`unit-${name}`);
const detail = (page: Page, name: string) => page.getByRole('region', { name: `Estado de ${name}`, exact: true });
async function start(page: Page) { await page.goto(fixture); await page.getByRole('tab', { name: 'Servicios', exact: true }).click(); await expect(row(page, 'backup.service')).toBeVisible(); await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click(); }
async function select(page: Page, name: string) { await row(page, name).getByRole('button', { name, exact: true }).click(); await expect(detail(page, name).locator('.system-status')).toContainText(name); }
async function action(page: Page, name: string, label: string, typed?: string) {
  await detail(page, name).getByRole('button', { name: label, exact: true }).click();
  const dialog = page.getByRole('dialog', { name: `${label} · ${name}`, exact: true });
  if (typed !== undefined) await dialog.getByRole('textbox').fill(typed);
  await dialog.getByRole('button', { name: 'Confirmar', exact: true }).click(); await expect(dialog).toHaveCount(0);
}
async function observe(page: Page) {
  await page.evaluate(() => {
    const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> }; systemCalls: { cmd: string; args: Record<string, unknown> }[] };
    runtime.systemCalls = []; const invoke = runtime.__TAURI_INTERNALS__.invoke;
    runtime.__TAURI_INTERNALS__.invoke = (cmd, args) => { runtime.systemCalls.push({ cmd, args: args as Record<string, unknown> }); return invoke(cmd, args); };
  });
}
const calls = (page: Page) => page.evaluate(() => (window as unknown as { systemCalls: { cmd: string; args: Record<string, unknown> }[] }).systemCalls);
async function logsTab(page: Page) { await page.getByRole('tab', { name: 'Logs', exact: true }).click(); }

test('services list highlights and counts failures; combined filters and remembered host', async ({ page }) => {
  await start(page); await expect(page.locator('.system-unit-list tbody tr')).toHaveCount(8); await expect(row(page, 'backup.service')).toHaveClass(/system-failed/);
  await expect(page.locator('.system-summary')).toContainText('1 con fallos');
  await page.getByRole('button', { name: '1 con fallos', exact: true }).click(); await expect(page.locator('.system-unit-list tbody tr')).toHaveCount(1);
  await page.getByRole('combobox', { name: 'Estado del servicio', exact: true }).selectOption('all');
  await page.getByRole('textbox', { name: 'Filtrar por nombre o descripción' }).fill('PROCESADOR tareas'); await expect(row(page, 'worker.service')).toBeVisible(); await expect(page.locator('.system-unit-list tbody tr')).toHaveCount(1);
  await page.getByRole('textbox', { name: 'Filtrar por nombre o descripción' }).fill('');
  await page.getByRole('combobox', { name: 'Estado del servicio', exact: true }).selectOption('running'); await expect(page.locator('.system-unit-list tbody tr')).toHaveCount(5);
  await page.getByRole('combobox', { name: 'Estado del servicio', exact: true }).selectOption('inactive'); await page.getByRole('combobox', { name: 'Inicio automático', exact: true }).selectOption('disabled'); await expect(page.locator('.system-unit-list tbody tr')).toHaveCount(1);
  await page.getByRole('combobox', { name: 'Host de Sistema', exact: true }).selectOption('api-01'); await page.getByRole('button', { name: 'Hosts', exact: true }).first().click(); await page.getByRole('tab', { name: 'Sistema', exact: true }).click(); await expect(page.getByRole('combobox', { name: 'Host de Sistema', exact: true })).toHaveValue('api-01');
});

test('start, stop, restart, reload and enable/disable require confirmation and refresh status', async ({ page }) => {
  await start(page); await select(page, 'worker.service');
  await detail(page, 'worker.service').getByRole('button', { name: 'Iniciar', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Cancelar', exact: true }).click(); await expect(row(page, 'worker.service')).toContainText('Inactivo');
  for (const label of ['Iniciar', 'Reiniciar']) { await action(page, 'worker.service', label); await expect(row(page, 'worker.service').locator('.system-state')).toHaveText('Activo'); }
  await action(page, 'worker.service', 'Detener'); await expect(row(page, 'worker.service').locator('.system-state')).toHaveText('Inactivo');
  await action(page, 'worker.service', 'Habilitar'); await expect(row(page, 'worker.service')).toContainText('Habilitado'); await action(page, 'worker.service', 'Deshabilitar'); await expect(row(page, 'worker.service')).toContainText('Deshabilitado');
  await select(page, 'nginx.service'); await action(page, 'nginx.service', 'Recargar'); await expect(detail(page, 'nginx.service').locator('.system-status')).toContainText('active (running)');
  await select(page, 'legacy.service'); await expect(detail(page, 'legacy.service').getByRole('button')).toHaveCount(1);
});

test('critical stop, restart and disable block wrong names and support keyboard confirmation', async ({ page }) => {
  await start(page); await observe(page); await select(page, 'ssh.service');
  for (const label of ['Reiniciar', 'Deshabilitar', 'Detener']) {
    await detail(page, 'ssh.service').getByRole('button', { name: label, exact: true }).click(); const dialog = page.getByRole('dialog');
    await expect(dialog).toContainText('puede cortar el acceso al servidor'); const submit = dialog.getByRole('button', { name: 'Confirmar', exact: true }); await expect(submit).toBeDisabled();
    const input = dialog.getByRole('textbox', { name: 'Escribe ssh.service', exact: true }); await input.fill('SSH.service'); await expect(submit).toBeDisabled(); await input.press('Enter'); await expect(dialog).toBeVisible();
    await input.fill('ssh.service'); await expect(submit).toBeEnabled(); await submit.focus(); await page.keyboard.press('Enter'); await expect(dialog).toHaveCount(0);
  }
  const actions = (await calls(page)).filter(c => c.cmd === 'system_unit_action'); expect(actions).toHaveLength(3); expect(actions.every(c => c.args.confirm === 'ssh.service')).toBe(true);
});

test('unit logs, journal priority and multiple sources preserve source settings and stop on close', async ({ page }) => {
  await start(page); await observe(page); await select(page, 'nginx.service'); await detail(page, 'nginx.service').getByRole('button', { name: 'Ver logs', exact: true }).click();
  await expect(page.getByRole('tab', { name: 'Logs', exact: true })).toHaveAttribute('aria-selected', 'true'); await expect(page.locator('.system-log-panel')).toHaveCount(1);
  await page.getByRole('tab', { name: 'Logs', exact: true }).focus(); await page.keyboard.press('ArrowLeft'); await expect(page.getByRole('tab', { name: 'Servicios', exact: true })).toBeFocused(); await page.keyboard.press('ArrowRight'); await expect(page.getByRole('tab', { name: 'Logs', exact: true })).toBeFocused(); await expect(page.locator('.system-log-panel')).toHaveCount(1);
  await page.getByRole('combobox', { name: 'Prioridad máxima', exact: true }).selectOption('3'); await page.getByRole('button', { name: 'Abrir fuente', exact: true }).click(); await expect(page.locator('.system-log-panel')).toHaveCount(2);
  await expect(page.locator('.system-log-panel').last().locator('.log-line').first()).toContainText('Mensaje ficticio');
  await page.getByRole('combobox', { name: 'Fuente de logs', exact: true }).selectOption('docker'); await page.getByRole('textbox', { name: 'Nombre o ID del contenedor', exact: true }).fill('tienda-web-1'); await page.getByRole('button', { name: 'Abrir fuente', exact: true }).click(); await expect(page.locator('.system-log-panel')).toHaveCount(3);
  await expect.poll(async () => (await calls(page)).filter(c => c.cmd === 'log_stream_start').length).toBe(3);
  const sources = (await calls(page)).filter(c => c.cmd === 'log_stream_start').map(c => c.args.source); expect(sources).toEqual([{ kind: 'journal', unit: 'nginx.service', priority: null, sudo: false }, { kind: 'journal', unit: 'nginx.service', priority: 3, sudo: false }, { kind: 'docker', container: 'tienda-web-1', sudo: false }]);
  await page.getByRole('button', { name: 'Cerrar fuente tienda-web-1', exact: true }).click(); await expect(page.locator('.system-log-panel')).toHaveCount(2); await expect.poll(async () => (await calls(page)).filter(c => c.cmd === 'log_stream_stop').length).toBe(1);
  await page.getByRole('combobox', { name: 'Host de Sistema', exact: true }).selectOption('api-01'); await expect(page.locator('.system-log-panel')).toHaveCount(0); await expect.poll(async () => (await calls(page)).filter(c => c.cmd === 'log_stream_stop').length).toBe(3);
});

test('file favorites CRUD remembers sudo, validates paths, scopes by host and opens saved source', async ({ page }) => {
  await start(page); await observe(page); await logsTab(page); await page.getByRole('combobox', { name: 'Fuente de logs', exact: true }).selectOption('file');
  await page.getByRole('textbox', { name: 'Ruta absoluta del archivo', exact: true }).fill('relative.log'); await expect(page.getByRole('button', { name: 'Abrir fuente', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Guardar archivo favorito', exact: true }).click(); let dialog = page.getByRole('dialog'); await dialog.getByRole('textbox', { name: 'Nombre del favorito', exact: true }).fill('Nginx'); await dialog.getByRole('textbox', { name: 'Ruta absoluta del archivo', exact: true }).fill('/var/log/nginx/error.log'); await dialog.getByRole('checkbox', { name: 'Usar sudo', exact: true }).check(); await dialog.getByRole('button', { name: 'Añadir', exact: true }).click(); await expect(dialog).toHaveCount(0);
  await page.getByRole('button', { name: 'Editar Nginx', exact: true }).click(); dialog = page.getByRole('dialog'); await expect(dialog.getByRole('checkbox')).toBeChecked(); await dialog.getByRole('textbox', { name: 'Nombre del favorito', exact: true }).fill('Errores'); await dialog.getByRole('textbox', { name: 'Ruta absoluta del archivo', exact: true }).fill('/var/log/nginx/access.log'); await dialog.getByRole('button', { name: 'Guardar', exact: true }).click(); await expect(dialog).toHaveCount(0); await expect(page.locator('.system-favorite')).toHaveCount(1);
  await page.getByRole('combobox', { name: 'Host de Sistema', exact: true }).selectOption('api-01'); await page.getByRole('combobox', { name: 'Fuente de logs', exact: true }).selectOption('file'); await expect(page.locator('.system-favorite')).toHaveCount(0);
  await page.getByRole('combobox', { name: 'Host de Sistema', exact: true }).selectOption('web-01'); await page.getByRole('combobox', { name: 'Fuente de logs', exact: true }).selectOption('file'); await page.getByRole('button', { name: 'Abrir Errores', exact: true }).click();
  const prompt = page.getByRole('dialog', { name: 'Permisos de administrador', exact: true }); await prompt.getByLabel('Contraseña sudo', { exact: true }).fill(['Ficticia', 'Sudo', '2026'].join('-')); await prompt.getByRole('button', { name: 'Continuar', exact: true }).click(); await expect(page.locator('.system-log-panel .log-line').first()).toContainText('Mensaje ficticio');
  expect((await calls(page)).filter(c => c.cmd === 'log_stream_start').at(-1)?.args.source).toEqual({ kind: 'file', path: '/var/log/nginx/access.log', sudo: true });
  await page.getByRole('button', { name: 'Borrar Errores', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Borrar', exact: true }).click(); await expect(page.locator('.system-favorite')).toHaveCount(0);
});

test('host without systemd can still open file logs; monitoring opens host journal', async ({ page }) => {
  await start(page); await page.getByRole('combobox', { name: 'Host de Sistema', exact: true }).selectOption('db-02'); await expect(page.getByRole('heading', { name: 'Este host no usa systemd', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Logs', exact: true }).click(); await page.getByRole('combobox', { name: 'Fuente de logs', exact: true }).selectOption('file'); await page.getByRole('textbox', { name: 'Ruta absoluta del archivo', exact: true }).fill('/var/log/messages'); await page.getByRole('button', { name: 'Abrir fuente', exact: true }).click(); await expect(page.locator('.system-log-panel .log-line').first()).toContainText('Mensaje ficticio');
  await page.getByRole('button', { name: 'Monitoreo', exact: true }).first().click(); await page.getByRole('button', { name: 'Ver logs', exact: true }).click(); await expect(page.getByRole('tab', { name: 'Logs', exact: true })).toHaveAttribute('aria-selected', 'true'); await expect(page.getByRole('combobox', { name: 'Host de Sistema', exact: true })).toHaveValue('web-01'); await expect(page.locator('.system-log-panel')).toContainText('Todo el sistema');
});

test('system action sudo recovery and detailed command errors stay visible', async ({ page }) => {
  await start(page); await page.getByRole('combobox', { name: 'Host de Sistema', exact: true }).selectOption('web-02'); await select(page, 'worker.service'); await detail(page, 'worker.service').getByRole('button', { name: 'Iniciar', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Confirmar', exact: true }).click();
  const prompt = page.getByRole('dialog', { name: 'Permisos de administrador', exact: true }); await prompt.getByLabel('Contraseña sudo', { exact: true }).fill(['Ficticia', 'Sudo', '2026'].join('-')); await prompt.getByRole('button', { name: 'Continuar', exact: true }).click(); await expect(row(page, 'worker.service').locator('.system-state')).toHaveText('Activo');
  await detail(page, 'worker.service').getByRole('button', { name: 'Recargar', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Confirmar', exact: true }).click(); await expect(page.getByRole('alert').filter({ hasText: 'El comando de systemd falló' })).toContainText('Unit cannot be reloaded.');
});

for (const [theme, width, height] of [['dark', 1440, 900], ['light', 1440, 900], ['dark', 768, 1024], ['light', 768, 1024]] as const) {
  test(`Sistema ${theme} ${width} services, confirmation and log panels fit without errors`, async ({ page }) => {
    const errors: string[] = [], failures: string[] = [];
    page.on('pageerror', e => errors.push(e.message)); page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); }); page.on('requestfailed', r => { if (r.failure()?.errorText !== 'net::ERR_ABORTED') failures.push(r.url()); }); page.on('response', r => { if (r.status() >= 400) failures.push(`${r.status()} ${r.url()}`); });
    await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme }); await start(page);
    await page.screenshot({ path: resolve(`../dev/evidence/system-services-${theme}-${width}.png`), animations: 'disabled' });
    expect(await page.locator('.system-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    if (width === 768) { const table = page.getByRole('region', { name: 'Lista de servicios, desplaza para ver todas las columnas', exact: true }); await table.focus(); await page.keyboard.press('ArrowRight'); await expect.poll(() => table.evaluate(el => el.scrollLeft)).toBeGreaterThan(0); }
    await select(page, 'ssh.service'); await detail(page, 'ssh.service').getByRole('button', { name: 'Detener', exact: true }).click(); await expect(page.getByRole('dialog')).toBeVisible(); await page.getByRole('dialog').getByRole('button', { name: 'Cancelar', exact: true }).click();
    await detail(page, 'ssh.service').getByRole('button', { name: 'Ver logs', exact: true }).click(); await expect(page.locator('.system-log-panel .log-line').first()).toBeVisible();
    await page.screenshot({ path: resolve(`../dev/evidence/system-logs-${theme}-${width}.png`), animations: 'disabled' }); expect(await page.locator('.system-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true); expect(errors).toEqual([]); expect(failures).toEqual([]);
  });
}


test('refresh and reselect reload status; actions request the status only once', async ({ page }) => {
  await start(page); await observe(page); await select(page, 'nginx.service');
  await page.evaluate(() => (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke('system_unit_action', { hostId: 'web-01', unit: 'nginx.service', action: 'stop', confirm: null }));
  await select(page, 'nginx.service'); await expect(detail(page, 'nginx.service').locator('.system-status')).toContainText('inactive (dead)');
  const refresh = page.getByRole('button', { name: 'Actualizar servicios', exact: true });
  await refresh.click(); await expect(refresh).toBeEnabled(); await expect(row(page, 'nginx.service').locator('.system-state')).toHaveText('Inactivo');
  await action(page, 'nginx.service', 'Iniciar'); await expect(refresh).toBeEnabled(); await expect(detail(page, 'nginx.service').locator('.system-status')).toContainText('active (running)');
  expect((await calls(page)).filter(c => c.cmd === 'system_unit_status')).toHaveLength(4);
});

test('journal accepts escaped units and Docker accepts slash names with target-specific validation', async ({ page }) => {
  await start(page); await observe(page); await logsTab(page);
  const open = page.getByRole('button', { name: 'Abrir fuente', exact: true });
  const unitInput = page.getByRole('textbox', { name: 'Unidad de journal (opcional)', exact: true });
  await unitInput.fill('a/b'); await expect(open).toBeDisabled();
  const escaped = String.raw`systemd-fsck@dev-disk-by\x2duuid-1.service`;
  await unitInput.fill(escaped); await expect(open).toBeEnabled(); await open.click();
  await expect(page.locator('.system-log-panel .log-line').first()).toContainText('Mensaje ficticio');
  await page.getByRole('combobox', { name: 'Fuente de logs', exact: true }).selectOption('docker');
  const container = page.getByRole('textbox', { name: 'Nombre o ID del contenedor', exact: true });
  await container.fill(String.raw`a\b`); await expect(open).toBeDisabled();
  await container.fill('ns/web'); await expect(open).toBeEnabled(); await open.click();
  await expect.poll(async () => (await calls(page)).filter(c => c.cmd === 'log_stream_start').length).toBe(2);
  expect((await calls(page)).filter(c => c.cmd === 'log_stream_start').map(c => c.args.source)).toEqual([{ kind: 'journal', unit: escaped, priority: null, sudo: false }, { kind: 'docker', container: 'ns/web', sudo: false }]);
});
