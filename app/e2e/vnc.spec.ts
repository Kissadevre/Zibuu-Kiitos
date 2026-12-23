import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
// Vite can consume window errors before Playwright's pageerror event.
test.beforeEach(async ({ page }) => { await page.addInitScript(() => { window.addEventListener('error', event => { if (event.message) console.error(event.message); }); }); });
const start = async (page: Page) => { await page.goto('/?scenario=workspace#/desktops'); await expect(page.getByTestId('desktop-studio')).toBeVisible(); for (const close of await page.locator('.toast').getByRole('button', { name: 'Cerrar', exact: true }).all()) await close.click(); };
const invoke = <T>(page: Page, cmd: string, args: object = {}) => page.evaluate(({ cmd, args }) => (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<T> } }).__TAURI_INTERNALS__.invoke(cmd, args), { cmd, args });
type State = { active: number; history: { desktopId: string; sessionId: string; openedAt: number; input: { type: string; data: number[] }[]; closed: boolean }[]; screenshots: { name: string; bytes: number[] }[] };
const state = (page: Page) => invoke<State>(page, 'vnc_mock_state');
async function open(page: Page, id = 'studio') { await page.getByTestId(`desktop-${id}`).getByRole('button', { name: 'Abrir escritorio', exact: true }).click(); }
async function connected(page: Page, id = 'studio') { await expect(page.getByTestId(`vnc-screen-${id}`).getByRole('status')).toHaveText('Conectado'); await expect.poll(() => page.getByTestId(`vnc-screen-${id}`).locator('canvas').evaluate(c => (c as HTMLCanvasElement).width)).toBe(640); }
async function back(page: Page) { await page.getByRole('tab', { name: 'Escritorios', exact: true }).click(); }
async function mosaics(page: Page) { await page.locator('.context-sidebar').getByRole('button', { name: /^Mosaicos/ }).click(); }
const dialog = (page: Page) => page.getByRole('dialog');
const save = async (page: Page, label = 'Guardar') => { await dialog(page).getByRole('button', { name: label, exact: true }).click(); await expect(dialog(page)).toHaveCount(0); };

test('desktop CRUD validates SSH, defaults, password preservation/removal and confirmed deletion', async ({ page }) => {
  await start(page); await page.getByRole('button', { name: 'Añadir escritorio', exact: true }).click();
  await dialog(page).getByRole('textbox', { name: 'Nombre', exact: true }).fill('Diseño nuevo');
  await expect(dialog(page).getByRole('button', { name: 'Crear', exact: true })).toBeDisabled();
  await expect(dialog(page).getByLabel('Dirección VNC', { exact: true })).toHaveValue('127.0.0.1'); await expect(dialog(page).getByLabel('Puerto VNC', { exact: true })).toHaveValue('5900');
  await expect(dialog(page).getByRole('slider', { name: /Calidad/ })).toHaveValue('6'); await expect(dialog(page).getByRole('slider', { name: /Compresión/ })).toHaveValue('2');
  await dialog(page).getByLabel('Host SSH', { exact: true }).selectOption('web-01'); await dialog(page).getByLabel('Contraseña VNC', { exact: true }).fill(['Demo', '26'].join('-')); await expect(dialog(page).getByLabel('Contraseña VNC', { exact: true })).toHaveAttribute('maxlength', '8'); await save(page, 'Crear');
  await page.getByRole('button', { name: 'Editar Diseño nuevo', exact: true }).click(); await expect(dialog(page)).toContainText('Contraseña guardada'); await expect(dialog(page).getByLabel('Contraseña VNC', { exact: true })).toHaveValue(''); await dialog(page).getByLabel('Nombre', { exact: true }).fill('Diseño editado'); await save(page);
  await page.getByRole('button', { name: 'Editar Diseño editado', exact: true }).click(); await expect(dialog(page)).toContainText('Contraseña guardada'); await dialog(page).getByLabel('Quitar contraseña', { exact: true }).check(); await dialog(page).getByLabel('Modo de conexión').selectOption('direct'); await expect(dialog(page)).toContainText('solo dentro de una VPN'); await save(page);
  await page.getByRole('button', { name: 'Editar Diseño editado', exact: true }).click(); await expect(dialog(page).getByText('Contraseña guardada', { exact: true })).toHaveCount(0); await dialog(page).getByRole('button', { name: 'Cancelar', exact: true }).click();
  await page.reload(); const card = page.locator('.vnc-card').filter({ has: page.getByRole('heading', { name: 'Diseño editado', exact: true }) }); await expect(card).toBeVisible();
  await card.getByRole('button', { name: 'Borrar Diseño editado', exact: true }).click(); await dialog(page).getByRole('button', { name: 'Cancelar', exact: true }).click(); await expect(card).toBeVisible();
  await card.getByRole('button', { name: 'Borrar Diseño editado', exact: true }).click(); await dialog(page).getByRole('button', { name: 'Borrar', exact: true }).click(); await expect(card).toHaveCount(0);
});

test('mosaic CRUD preserves selected order, columns and tile settings', async ({ page }) => {
  await start(page); await mosaics(page); await page.getByRole('button', { name: 'Crear mosaico', exact: true }).click(); await dialog(page).getByLabel('Nombre', { exact: true }).fill('Equipo');
  await expect(dialog(page).getByRole('button', { name: 'Crear', exact: true })).toBeDisabled();
  await dialog(page).getByRole('combobox', { name: 'Añadir al mosaico', exact: true }).selectOption('studio'); await dialog(page).getByRole('combobox', { name: 'Añadir al mosaico', exact: true }).selectOption('office');
  await dialog(page).getByRole('button', { name: 'Subir Oficina · VPN', exact: true }).click(); await expect(dialog(page).locator('.vnc-order li').first()).toContainText('Oficina · VPN');
  await dialog(page).getByLabel('Columnas', { exact: true }).selectOption('2'); await expect(dialog(page).getByRole('slider', { name: /Calidad/ })).toHaveValue('2'); await expect(dialog(page).getByRole('slider', { name: /Compresión/ })).toHaveValue('9'); await save(page, 'Crear');
  await page.getByRole('button', { name: 'Editar Equipo', exact: true }).click(); await expect(dialog(page).locator('.vnc-order li').first()).toContainText('Oficina · VPN'); await expect(dialog(page).getByLabel('Columnas', { exact: true })).toHaveValue('2'); await dialog(page).getByLabel('Nombre', { exact: true }).fill('Equipo editado'); await save(page); await page.reload(); await mosaics(page);
  const card = page.locator('.vnc-card').filter({ has: page.getByRole('heading', { name: 'Equipo editado', exact: true }) }); await card.getByRole('button', { name: 'Borrar Equipo editado', exact: true }).click(); await dialog(page).getByRole('button', { name: 'Cancelar', exact: true }).click(); await expect(card).toBeVisible(); await card.getByRole('button', { name: 'Borrar Equipo editado', exact: true }).click(); await dialog(page).getByRole('button', { name: 'Borrar', exact: true }).click(); await expect(card).toHaveCount(0);
});

test('large view renders real pixels; pointer, keyboard and all special keys reach RFB', async ({ page }) => {
  await start(page); await open(page); await connected(page);
  const canvas = page.locator('.vnc-canvas canvas'); expect(await canvas.evaluate(c => Array.from((c as HTMLCanvasElement).getContext('2d')!.getImageData(10, 50, 1, 1).data))).not.toEqual([0, 0, 0, 0]);
  const encodingPacket = (await state(page)).history[0]!.input.filter(i => i.type === 'encodings').at(-1)!; const encodings = Array.from({ length: (encodingPacket.data.length - 4) / 4 }, (_, i) => new DataView(new Uint8Array(encodingPacket.data).buffer).getInt32(4 + i * 4)); expect(encodings).toContain(-26); expect(encodings).toContain(-254);
  await canvas.click({ position: { x: 50, y: 70 } }); await expect(canvas).toBeFocused(); await canvas.press('a');
  for (const key of ['cad', ...Array.from({ length: 12 }, (_, i) => `f${i + 1}`), 'super', 'altTab', 'escape', 'print']) { await page.getByRole('combobox', { name: 'Teclas especiales', exact: true }).selectOption(key); await page.getByRole('button', { name: 'Enviar combinación', exact: true }).click(); }
  const input = (await state(page)).history[0]!.input; expect(input.some(i => i.type === 'pointer' && i.data[1] === 1)).toBe(true);
  const keysyms = input.filter(i => i.type === 'key' && i.data[1] === 1).map(i => new DataView(new Uint8Array(i.data).buffer).getUint32(4));
  for (const keysym of [97, 0xffff, 0xffbe, 0xffc9, 0xffeb, 0xff09, 0xff1b, 0xff61]) expect(keysyms).toContain(keysym);
  await expect(page.locator('.vnc-focus-hint')).toContainText('teclas irán al escritorio');
});

test('clipboard in both directions, graceful fallback and PNG screenshot dialog command', async ({ page }) => {
  await start(page); await page.evaluate(() => {
    const runtime = window as unknown as { localClip: string; remoteClip: string }; runtime.localClip = 'Texto local: ñ';
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { readText: async () => runtime.localClip, writeText: async (text: string) => { runtime.remoteClip = text; } } });
  }); await open(page); await connected(page); await page.getByRole('button', { name: 'Pegar en el escritorio', exact: true }).click();
  await expect.poll(async () => (await state(page)).history[0]!.input.filter(i => i.type === 'clipboard').map(i => new TextDecoder('latin1').decode(new Uint8Array(i.data.slice(8))))).toContain('Texto local: ñ');
  await invoke(page, 'vnc_mock_clipboard', { desktopId: 'studio', text: 'Texto remoto: ñ' }); await expect.poll(() => page.evaluate(() => (window as unknown as { remoteClip: string }).remoteClip)).toBe('Texto remoto: ñ');
  await page.evaluate(() => Object.defineProperty(navigator, 'clipboard', { configurable: true, value: undefined })); await invoke(page, 'vnc_mock_clipboard', { desktopId: 'studio', text: 'Alternativa remota' }); await expect(dialog(page).getByRole('textbox', { name: 'Texto del portapapeles', exact: true })).toHaveValue('Alternativa remota'); await dialog(page).getByRole('button', { name: 'Cerrar', exact: true }).last().click();
  await page.getByRole('button', { name: 'Pegar en el escritorio', exact: true }).click(); await dialog(page).getByRole('textbox').fill('Alternativa local'); await dialog(page).getByRole('button', { name: 'Enviar texto', exact: true }).click(); await expect.poll(async () => (await state(page)).history[0]!.input.filter(i => i.type === 'clipboard').map(i => new TextDecoder('latin1').decode(new Uint8Array(i.data.slice(8))))).toContain('Alternativa local');
  await page.getByRole('button', { name: 'Capturar pantalla', exact: true }).click(); await expect(page.getByText('Captura guardada', { exact: true })).toBeVisible(); const capture = (await state(page)).screenshots[0]!; expect(capture.bytes.slice(0, 8)).toEqual([137, 80, 78, 71, 13, 10, 26, 10]); expect(capture.name).toBe('Estudio · Diseño');
});

test('mosaic tiles are live and view-only; control is explicit and limited to its tile; tile click opens a tab', async ({ page }) => {
  await start(page); await mosaics(page); await page.getByTestId('mosaic-office').getByRole('button', { name: 'Abrir mosaico', exact: true }).click(); await connected(page); await connected(page, 'office');
  const studio = page.getByTestId('vnc-screen-studio'), office = page.getByTestId('vnc-screen-office');
  const encodingPacket = (await state(page)).history.find(h => h.desktopId === 'studio')!.input.filter(i => i.type === 'encodings').at(-1)!; const encodings = Array.from({ length: (encodingPacket.data.length - 4) / 4 }, (_, i) => new DataView(new Uint8Array(encodingPacket.data).buffer).getInt32(4 + i * 4)); expect(encodings).toContain(-30); expect(encodings).toContain(-247);
  await studio.getByRole('button', { name: 'Controlar aquí', exact: true }).click(); await expect(studio).toHaveClass(/vnc-controlled/); await studio.locator('canvas').click(); await studio.locator('canvas').press('b');
  await expect.poll(async () => (await state(page)).history.find(h => h.desktopId === 'studio')!.input.filter(i => i.type === 'key').length).toBeGreaterThan(0); expect((await state(page)).history.find(h => h.desktopId === 'office')!.input.some(i => i.type === 'key')).toBe(false);
  await office.getByRole('button', { name: 'Controlar aquí', exact: true }).click(); await expect(studio).not.toHaveClass(/vnc-controlled/); await expect(office).toHaveClass(/vnc-controlled/); await office.locator('canvas').click(); await office.locator('canvas').press('c');
  await expect.poll(async () => (await state(page)).history.find(h => h.desktopId === 'office')!.input.filter(i => i.type === 'key').length).toBeGreaterThan(0);
  await studio.locator('.vnc-open-overlay').click(); await expect(page.getByRole('tab', { name: 'Estudio · Diseño', exact: true })).toHaveAttribute('aria-selected', 'true'); await connected(page);
  expect((await state(page)).history.slice(0, 2).every(h => h.closed)).toBe(true);
  await page.getByRole('tab', { name: 'Oficina', exact: true }).click(); await connected(page); await connected(page, 'office'); expect((await state(page)).active).toBe(2);
  await page.getByRole('button', { name: 'Hosts', exact: true }).first().click(); await expect.poll(async () => (await state(page)).active).toBe(0);
});

test('hidden mosaic disconnects, resumes staggered sessions and stops when closed or locked', async ({ page }) => {
  await start(page); await mosaics(page); await page.getByTestId('mosaic-nine').getByRole('button', { name: 'Abrir mosaico', exact: true }).click(); await expect(page.locator('.vnc-status.connected')).toHaveCount(9);
  const starts = (await state(page)).history.map(h => h.openedAt); expect(starts[8]! - starts[0]!).toBeGreaterThanOrEqual(1000);
  await page.evaluate(() => { Object.defineProperty(document, 'hidden', { configurable: true, value: true }); document.dispatchEvent(new Event('visibilitychange')); }); await expect.poll(async () => (await state(page)).active).toBe(0);
  await page.evaluate(() => { Object.defineProperty(document, 'hidden', { configurable: true, value: false }); document.dispatchEvent(new Event('visibilitychange')); }); await expect(page.locator('.vnc-status.connected')).toHaveCount(9);
  await page.getByRole('button', { name: 'Cerrar pestaña Sala de operaciones', exact: true }).click(); await expect.poll(async () => (await state(page)).active).toBe(0);
  await mosaics(page); await page.getByTestId('mosaic-office').getByRole('button', { name: 'Abrir mosaico', exact: true }).click(); await connected(page); await page.getByRole('button', { name: 'Bloquear bóveda', exact: true }).click(); await expect(page.locator('.vnc-screen')).toHaveCount(0);
});

for (const [id, message] of [['auth', 'La contraseña VNC es incorrecta'], ['unsupported', 'VeNCrypt, ARD']] as const) test(`${id} shows friendly errors and an edit action`, async ({ page }) => {
  await start(page); await open(page, id); await expect(page.getByRole('alert')).toContainText(message); await expect(page.getByRole('alert').getByRole('button', { name: 'Editar conexión', exact: true })).toBeVisible();
  if (id === 'auth') { await page.getByRole('alert').getByRole('button').click(); await dialog(page).getByLabel('Contraseña VNC', { exact: true }).fill(['Demo', '26'].join('-')); await save(page); await connected(page, id); }
});
for (const [host, message] of [['timeout.example', 'tiempo de espera'], ['offline.example', 'Revisa el servidor VNC'], ['password.example', 'requiere una contraseña VNC'], ['refused.example', 'Servidor en mantenimiento']] as const) test(`${host} maps transport failures`, async ({ page }) => {
  await start(page); await page.getByRole('button', { name: 'Editar Estudio · Diseño', exact: true }).click(); await dialog(page).getByLabel('Dirección VNC', { exact: true }).fill(host); await save(page); await open(page); await expect(page.getByRole('alert')).toContainText(message); await expect(page.getByRole('button', { name: 'Reconectar', exact: true })).toBeVisible();
});
test('server disconnect reports reason and reconnects', async ({ page }) => { await start(page); await open(page, 'drops'); await connected(page, 'drops'); await expect(page.getByRole('alert')).toContainText('Se interrumpió la conexión'); await page.getByRole('button', { name: 'Reconectar', exact: true }).click(); await connected(page, 'drops'); });

for (const [theme, width, height] of [['dark', 1440, 900], ['light', 1440, 900], ['dark', 768, 1024], ['light', 768, 1024]] as const) test(`VNC ${theme} ${width} desktop, form, large view and nine-tile mosaic fit without runtime errors`, async ({ page }) => {
  const errors: string[] = [], failures: string[] = []; page.on('pageerror', e => errors.push(e.message)); page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); }); page.on('requestfailed', r => { if (r.failure()?.errorText !== 'net::ERR_ABORTED') failures.push(r.url()); }); page.on('response', r => { if (r.status() >= 400) failures.push(`${r.status()} ${r.url()}`); });
  await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme }); await start(page);
  await page.screenshot({ path: resolve(`../dev/evidence/vnc-list-${theme}-${width}.png`), animations: 'disabled' }); await page.getByRole('button', { name: 'Añadir escritorio', exact: true }).click(); await page.screenshot({ path: resolve(`../dev/evidence/vnc-form-${theme}-${width}.png`), animations: 'disabled' }); await dialog(page).getByRole('button', { name: 'Cancelar', exact: true }).click(); await open(page); await connected(page); await page.screenshot({ path: resolve(`../dev/evidence/vnc-large-${theme}-${width}.png`), animations: 'disabled' });
  await back(page); await mosaics(page); await page.getByTestId('mosaic-nine').getByRole('button', { name: 'Abrir mosaico', exact: true }).click(); await expect(page.locator('.vnc-status.connected')).toHaveCount(9); await expect.poll(() => page.locator('.vnc-tile canvas').evaluateAll(cs => cs.every(c => (c as HTMLCanvasElement).width === 640))).toBe(true);
  expect(await page.locator('.vnc-session-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true); await page.screenshot({ path: resolve(`../dev/evidence/vnc-mosaic-${theme}-${width}.png`), animations: 'disabled' }); expect(errors).toEqual([]); expect(failures).toEqual([]);
});


test('closing a live session leaves no delayed disconnect errors or orphan sessions', async ({ page }) => {
  const errors: string[] = []; page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); }); page.on('pageerror', e => errors.push(e.message));
  await start(page); await open(page); await connected(page); await page.clock.install(); await back(page); await page.clock.runFor(5000);
  expect((await state(page)).active).toBe(0); expect(errors).toEqual([]);
});


test('mosaic picker enforces sixteen desktops and keeps ordering controls usable', async ({ page }) => {
  await start(page);
  for (let i = 0; i < 5; i++) await invoke(page, 'vnc_save', { id: null, input: { name: `Extra ${i}`, host_id: null, mode: 'direct', vnc_host: '127.0.0.1', vnc_port: 5900, password: null, quality: 6, compression: 2 } });
  await page.reload(); await mosaics(page); await page.getByRole('button', { name: 'Crear mosaico', exact: true }).click(); await dialog(page).getByLabel('Nombre', { exact: true }).fill('Dieciséis');
  const picker = dialog(page).getByRole('combobox', { name: 'Añadir al mosaico', exact: true });
  for (let i = 0; i < 16; i++) { const id = await picker.locator('option').nth(1).getAttribute('value'); await picker.selectOption(id!); }
  await expect(picker).toBeDisabled(); await expect(dialog(page).locator('.vnc-order li')).toHaveCount(16);
  await dialog(page).getByRole('button', { name: 'Quitar Estudio · Diseño', exact: true }).click(); await expect(picker).toBeEnabled(); await expect(dialog(page).locator('.vnc-order li')).toHaveCount(15); await save(page, 'Crear');
});

test('connection cap reports an actionable error at thirty-two live sessions', async ({ page }) => {
  await start(page);
  await page.evaluate(async () => {
    const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> } };
    for (let i = 0; i < 32; i++) await runtime.__TAURI_INTERNALS__.invoke('vnc_open', { desktopId: 'office', onData: { onmessage: () => {} } });
  });
  await open(page); await expect(page.getByRole('alert')).toContainText('hasta 32 escritorios');
  await invoke(page, 'vnc_close_all'); await page.getByRole('button', { name: 'Reconectar', exact: true }).click(); await connected(page);
});

test('resizing a live mosaic and its sidebar produces no window errors', async ({ page }) => {
  const errors: string[] = []; page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); }); page.on('pageerror', e => errors.push(e.message));
  await start(page); await mosaics(page); await page.getByTestId('mosaic-nine').getByRole('button', { name: 'Abrir mosaico', exact: true }).click(); await expect(page.locator('.vnc-status.connected')).toHaveCount(9);
  for (const width of [768, 1440, 768, 1440]) {
    await page.setViewportSize({ width, height: 1024 });
    await expect(page.locator('.vnc-live-grid')).toHaveAttribute('style', new RegExp(`repeat\\(${width === 768 ? 2 : 3}`));
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  }
  await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click();
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  expect(errors).toEqual([]);
});
