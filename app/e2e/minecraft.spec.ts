import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
const fixture = '/?scenario=workspace#/minecraft';
const commandInput = (page: Page) => page.getByRole('textbox', { name: 'Comando RCON', exact: true });
async function start(page: Page) { await page.goto(fixture); await expect(page.getByTestId('mc-paper')).toBeVisible(); }
async function open(page: Page, id = 'paper') { await page.getByTestId(`mc-${id}`).getByRole('button', { name: 'Abrir consola', exact: true }).click(); await expect(commandInput(page)).toBeVisible(); }
async function send(page: Page, command: string) { await commandInput(page).fill(command); await commandInput(page).press('Enter'); await expect(commandInput(page)).toBeEnabled(); await expect(page.locator('.minecraft-entry').last().locator('.minecraft-answer')).not.toBeEmpty(); }
async function observe(page: Page) {
  await page.evaluate(() => {
    const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args?: unknown) => Promise<unknown> }; mcCalls: { cmd: string; args: Record<string, unknown> }[] };
    runtime.mcCalls = []; const invoke = runtime.__TAURI_INTERNALS__.invoke;
    runtime.__TAURI_INTERNALS__.invoke = (cmd, args) => { runtime.mcCalls.push({ cmd, args: args as Record<string, unknown> }); return invoke(cmd, args); };
  });
}
const calls = (page: Page) => page.evaluate(() => (window as unknown as { mcCalls: { cmd: string; args: Record<string, unknown> }[] }).mcCalls);
async function invoke(page: Page, cmd: string, args: object) { return page.evaluate(({ cmd, args }) => (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke(cmd, args), { cmd, args }); }

test('server CRUD validates SSH host, preserves stored password and requires delete confirmation', async ({ page }) => {
  await start(page); await page.getByRole('button', { name: 'Añadir servidor', exact: true }).click(); let dialog = page.getByRole('dialog');
  await dialog.getByRole('textbox', { name: 'Nombre del servidor', exact: true }).fill('Paper nuevo');
  await expect(dialog.getByRole('button', { name: 'Guardar', exact: true })).toBeDisabled(); await expect(dialog.getByRole('textbox', { name: 'Dirección RCON', exact: true })).toHaveValue('127.0.0.1'); await expect(dialog.getByRole('spinbutton', { name: 'Puerto RCON', exact: true })).toHaveValue('25575');
  await dialog.getByRole('combobox', { name: 'Host SSH', exact: true }).selectOption('web-01');
  await dialog.getByLabel('Contraseña RCON', { exact: true }).fill(['Ficticia', 'Rcon', '2026'].join('-')); await dialog.getByRole('textbox', { name: 'Carpeta del servidor', exact: true }).fill('/srv/nuevo'); await dialog.getByRole('checkbox', { name: 'Leer el log con sudo', exact: true }).check();
  await expect(dialog.getByRole('textbox', { name: 'Ruta del log (opcional)', exact: true })).toHaveAttribute('placeholder', '/srv/nuevo/logs/latest.log');
  await dialog.getByRole('button', { name: 'Guardar', exact: true }).click(); await expect(dialog).toHaveCount(0);
  await page.getByRole('button', { name: 'Editar Paper nuevo', exact: true }).click(); dialog = page.getByRole('dialog'); await expect(dialog).toContainText('Contraseña guardada'); await expect(dialog.getByLabel('Contraseña RCON', { exact: true })).toHaveValue(''); await expect(dialog.getByRole('checkbox')).toBeChecked();
  await dialog.getByRole('textbox', { name: 'Nombre del servidor', exact: true }).fill('Paper editado'); await dialog.getByRole('combobox', { name: 'Modo de conexión', exact: true }).selectOption('direct'); await dialog.getByRole('combobox', { name: 'Host SSH', exact: true }).selectOption({ label: 'Sin host asociado' }); await dialog.getByRole('button', { name: 'Guardar', exact: true }).click(); await expect(dialog).toHaveCount(0);
  await page.reload(); const card = page.locator('.minecraft-server').filter({ has: page.getByRole('heading', { name: 'Paper editado', exact: true }) }); await expect(card).toContainText('Conexión directa'); await card.getByRole('button', { name: 'Abrir consola', exact: true }).click(); await send(page, 'list'); await expect(page.locator('.minecraft-answer')).toContainText('jugadores conectados');
  await page.getByRole('button', { name: 'Ver servidores', exact: true }).click(); await card.getByRole('button', { name: 'Borrar Paper editado', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Cancelar', exact: true }).click(); await expect(card).toBeVisible(); await card.getByRole('button', { name: 'Borrar Paper editado', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Borrar', exact: true }).click(); await expect(card).toHaveCount(0);
});

test('commands render safe Minecraft colours, history arrows restore drafts and clear persists', async ({ page }) => {
  await start(page); await open(page); await expect(page.locator('.minecraft-audit')).toContainText('solo por su nombre');
  await send(page, '/list'); await expect(page.locator('.minecraft-command')).toHaveText('> list'); await expect(page.locator('.minecraft-answer .mc-bold')).toHaveCount(2); await expect(page.locator('.minecraft-answer .mc-color-a')).toHaveCount(5);
  await send(page, 'tps'); await expect(page.locator('.minecraft-answer .mc-color-e')).toContainText('18.80'); await expect(page.locator('.minecraft-answer .mc-color-c')).toContainText('14.80');
  const input = commandInput(page); await input.fill('say borrador'); await input.press('ArrowUp'); await expect(input).toHaveValue('tps'); await input.press('ArrowUp'); await expect(input).toHaveValue('list'); await input.press('ArrowDown'); await expect(input).toHaveValue('tps'); await input.press('ArrowDown'); await expect(input).toHaveValue('say borrador');
  await send(page, 'say <img src=x onerror=alert(1)>'); await expect(page.locator('.minecraft-answer').last()).toHaveText('[Servidor] <img src=x onerror=alert(1)>'); await expect(page.locator('.minecraft-answer img')).toHaveCount(0);
  await send(page, 'comando-inexistente'); await expect(page.locator('.minecraft-answer').last()).toContainText('Comando desconocido'); await expect(page.locator('.minecraft-answer .mc-underline')).toContainText('help');
  await page.getByRole('button', { name: 'Borrar historial', exact: true }).click(); await input.fill('nuevo borrador'); await input.press('ArrowUp'); await expect(input).toHaveValue('nuevo borrador'); await page.reload(); await page.getByRole('button', { name: 'Paper · Supervivencia', exact: true }).click(); await input.fill('otro borrador'); await input.press('ArrowUp'); await expect(input).toHaveValue('otro borrador');
});

test('Tab and suggested plugin commands merge cached help and refresh discovers new commands', async ({ page }) => {
  await start(page); await observe(page); await open(page); const input = commandInput(page);
  await expect(page.getByRole('status').filter({ hasText: 'comandos disponibles' })).toContainText('82 comandos');
  await input.fill('/tp'); await expect(page.getByRole('group', { name: 'Comandos sugeridos' }).getByRole('button')).toHaveCount(2); await input.press('Tab'); await expect(input).toHaveValue('/tp '); await expect(input).toBeFocused();
  await input.fill('ess'); await page.getByRole('button', { name: 'essentials:home', exact: true }).click(); await expect(input).toHaveValue('essentials:home '); await expect(input).toBeFocused();
  await input.fill('spar'); await expect(page.getByRole('group', { name: 'Comandos sugeridos' })).toHaveCount(0); await page.getByRole('button', { name: 'Actualizar comandos', exact: true }).click(); await expect(page.getByRole('button', { name: 'spark', exact: true })).toBeVisible();
  const completionCalls = (await calls(page)).filter(c => c.cmd === 'mc_completions'); expect(completionCalls.map(c => c.args.refresh)).toEqual([false, true]);
});

test('status polls each 10s, manual refresh works and polling stops on hidden document, module switch and close', async ({ page }) => {
  await start(page); await page.clock.install({ time: new Date('2026-12-23T00:00:00Z') }); await page.clock.pauseAt(new Date('2026-12-23T00:00:01Z')); await observe(page); await open(page); await expect(page.getByTestId('mc-online')).toHaveText('3 / 20');
  const statusCalls = async () => (await calls(page)).filter(c => c.cmd === 'mc_status').length;
  await page.clock.runFor(9999); expect(await statusCalls()).toBe(1); await page.clock.runFor(1); await expect(page.getByTestId('mc-online')).toHaveText('2 / 20');
  await expect(page.locator('.mc-tps-healthy')).toContainText('Normal'); await expect(page.locator('.mc-tps-degraded')).toContainText('Degradado'); await expect(page.locator('.mc-tps-low')).toContainText('Bajo'); await expect(page.locator('.minecraft-mspt')).toContainText('5.2 / 8.7 / 21.3 ms');
  await page.getByRole('button', { name: 'Actualizar estado', exact: true }).click(); await expect(page.getByTestId('mc-online')).toHaveText('3 / 20'); expect(await statusCalls()).toBe(3);
  await page.evaluate(() => { Object.defineProperty(document, 'hidden', { configurable: true, value: true }); document.dispatchEvent(new Event('visibilitychange')); }); await page.clock.runFor(20000); expect(await statusCalls()).toBe(3);
  await page.evaluate(() => { Object.defineProperty(document, 'hidden', { configurable: true, value: false }); document.dispatchEvent(new Event('visibilitychange')); }); await expect(page.getByTestId('mc-online')).toHaveText('2 / 20');
  await page.getByRole('button', { name: 'Hosts', exact: true }).first().click(); await expect(commandInput(page)).toHaveCount(0); const hiddenCount = await statusCalls(); await page.clock.runFor(20000); expect(await statusCalls()).toBe(hiddenCount);
  await page.getByRole('tab', { name: 'Minecraft', exact: true }).click(); await expect(commandInput(page)).toBeVisible(); await expect.poll(statusCalls).toBe(hiddenCount + 1);
  await page.getByRole('button', { name: 'Cerrar consola', exact: true }).click(); await expect(page.getByTestId('mc-paper')).toBeVisible(); const closedCount = await statusCalls(); await page.clock.runFor(20000); expect(await statusCalls()).toBe(closedCount);
});

test('latest.log uses the file source and stops on close; direct connection explains SSH requirement', async ({ page }) => {
  await start(page); await observe(page); await open(page); await expect(page.locator('.minecraft-log .log-line').first()).toContainText('Mensaje ficticio');
  expect((await calls(page)).find(c => c.cmd === 'log_stream_start')?.args).toMatchObject({ hostId: 'web-01', source: { kind: 'file', path: '/srv/paper/logs/latest.log', sudo: false } });
  await page.getByRole('button', { name: 'Cerrar consola', exact: true }).click(); await expect.poll(async () => (await calls(page)).filter(c => c.cmd === 'log_stream_stop').length).toBe(1);
  await open(page, 'no-password'); await expect(page.locator('.minecraft-log')).toContainText('asocia un host'); await expect(page.locator('.minecraft-log .log-viewer')).toHaveCount(0);
});

test('sudo is requested only for the file log and never for RCON commands', async ({ page }) => {
  await start(page); await observe(page); await page.getByRole('button', { name: 'Editar Paper · Supervivencia', exact: true }).click(); await page.getByRole('dialog').getByRole('checkbox', { name: 'Leer el log con sudo', exact: true }).check(); await page.getByRole('dialog').getByRole('button', { name: 'Guardar', exact: true }).click(); await expect(page.getByRole('dialog')).toHaveCount(0);
  await open(page); const prompt = page.getByRole('dialog', { name: 'Permisos de administrador', exact: true }); await expect(prompt).toBeVisible(); await prompt.getByLabel('Contraseña sudo', { exact: true }).fill(['Ficticia', 'Sudo', '2026'].join('-')); await prompt.getByRole('button', { name: 'Continuar', exact: true }).click(); await expect(page.locator('.minecraft-log .log-line').first()).toBeVisible();
  await send(page, 'list'); await expect(page.getByRole('dialog')).toHaveCount(0); expect((await calls(page)).filter(c => c.cmd === 'log_stream_start').at(-1)?.args.source).toEqual({ kind: 'file', path: '/srv/paper/logs/latest.log', sudo: true });
});

for (const [id, message] of [['no-password', 'Configura una contraseña RCON'], ['wrong-password', 'La contraseña RCON es incorrecta']] as const) {
  test(`${id} shows an actionable Spanish error and can edit credentials`, async ({ page }) => {
    await start(page); await open(page, id); await expect(page.getByRole('alert')).toContainText(message); await send(page, 'list'); await expect(page.locator('.minecraft-answer')).toContainText(message);
    await page.getByRole('alert').getByRole('button', { name: 'Editar conexión', exact: true }).click(); const dialog = page.getByRole('dialog'); await dialog.getByLabel('Contraseña RCON', { exact: true }).fill(['Ficticia', 'Rcon', '2026'].join('-')); await dialog.getByRole('button', { name: 'Guardar', exact: true }).click(); await expect(dialog).toHaveCount(0); await expect(page.getByRole('alert')).toHaveCount(0); await send(page, 'list'); await expect(page.locator('.minecraft-answer')).toContainText('jugadores conectados');
  });
}
for (const address of ['timeout.example', 'offline.example']) {
  test(`${address} explains server.properties and RCON port`, async ({ page }) => {
    await start(page); await page.getByRole('button', { name: 'Editar Paper · Supervivencia', exact: true }).click(); await page.getByRole('dialog').getByRole('textbox', { name: 'Dirección RCON', exact: true }).fill(address); await page.getByRole('dialog').getByRole('button', { name: 'Guardar', exact: true }).click(); await expect(page.getByRole('dialog')).toHaveCount(0); await open(page); await expect(page.getByRole('alert')).toContainText('enable-rcon=true en server.properties'); await send(page, 'list'); await expect(page.locator('.minecraft-answer')).toContainText('puerto');
  });
}

test('history omits sensitive commands and action log records only their name', async ({ page }) => {
  await start(page); await open(page); await send(page, 'say hola'); await send(page, 'authme register privado'); await commandInput(page).press('ArrowUp'); await expect(commandInput(page)).toHaveValue('say hola');
  const history = await invoke(page, 'mc_history', { serverId: 'paper' }); expect(history).toEqual(['list', 'tps', 'say hola']);
  const audit = await invoke(page, 'audit_list', { filter: { host_id: null, module: 'minecraft', ok: true, text: '', limit: 100 } }); expect(JSON.stringify(audit)).toContain('authme'); expect(JSON.stringify(audit)).not.toContain('privado'); expect(JSON.stringify(audit)).not.toContain('say hola');
});

for (const [theme, width, height] of [['dark', 1440, 900], ['light', 1440, 900], ['dark', 768, 1024], ['light', 768, 1024]] as const) {
  test(`Minecraft ${theme} ${width} fits, colours meet AA and has no runtime or network errors`, async ({ page }) => {
    const errors: string[] = [], failures: string[] = [];
    page.on('pageerror', e => errors.push(e.message)); page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); }); page.on('requestfailed', r => { if (r.failure()?.errorText !== 'net::ERR_ABORTED') failures.push(r.url()); }); page.on('response', r => { if (r.status() >= 400) failures.push(`${r.status()} ${r.url()}`); });
    await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme }); await start(page); await expect(page.locator('html')).toHaveClass(theme === 'dark' ? /dark/ : /^(?!.*dark)/);
    await page.screenshot({ path: resolve(`../dev/evidence/minecraft-servers-${theme}-${width}.png`), animations: 'disabled' });
    await page.getByRole('button', { name: 'Añadir servidor', exact: true }).click(); await expect(page.getByRole('dialog')).toBeVisible(); await page.screenshot({ path: resolve(`../dev/evidence/minecraft-form-${theme}-${width}.png`), animations: 'disabled' }); await page.getByRole('dialog').getByRole('button', { name: 'Cancelar', exact: true }).click();
    await open(page); await send(page, 'list'); await send(page, 'tps'); await expect(page.locator('.minecraft-log .log-line').first()).toBeVisible(); await page.locator('.minecraft-view').evaluate(el => { el.scrollTop = 0; });
    expect(await page.locator('.minecraft-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    const contrasts = await page.evaluate(() => {
      const styles = getComputedStyle(document.documentElement);
      const luminance = (hex: string) => { const channels = hex.trim().slice(1).match(/../g)!.map(c => parseInt(c, 16) / 255).map(c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4); return channels[0]! * 0.2126 + channels[1]! * 0.7152 + channels[2]! * 0.0722; };
      const bg = luminance(styles.getPropertyValue('--body'));
      return [...'0123456789abcdef'].map(c => { const fg = luminance(styles.getPropertyValue(`--mc-${c}`)); return (Math.max(fg, bg) + 0.05) / (Math.min(fg, bg) + 0.05); });
    }); expect(Math.min(...contrasts)).toBeGreaterThanOrEqual(4.5);
    await page.screenshot({ path: resolve(`../dev/evidence/minecraft-console-${theme}-${width}.png`), animations: 'disabled' }); await page.locator('.minecraft-log').scrollIntoViewIfNeeded(); await page.screenshot({ path: resolve(`../dev/evidence/minecraft-log-${theme}-${width}.png`), animations: 'disabled' });
    expect(errors).toEqual([]); expect(failures).toEqual([]);
  });
}
