import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';

type Call = { command: string; args: Record<string, unknown> };
type Review = { calls: Call[]; defer: boolean; release?: () => void };
async function start(page: Page, module = 'zabbix', query = '') {
    await page.goto(`/?scenario=workspace&editorFixtures=1${query}#/${module}`);
    await expect(page.locator('.app-shell')).toBeVisible();
    await expect(page.locator(`.${module === 'hosts' ? 'hosts-layout' : module === 'desktops' ? 'vnc-manager' : `${module}-view`}`)).toBeVisible();
    await page.evaluate(() => {
        const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string, args?: Record<string, unknown>) => Promise<unknown> }; __quick: Review };
        runtime.__quick = { calls: [], defer: false };
        const original = runtime.__TAURI_INTERNALS__.invoke;
        runtime.__TAURI_INTERNALS__.invoke = async (command, args = {}) => {
            runtime.__quick.calls.push({ command, args });
            if (command === 'zabbix_update_problems' && runtime.__quick.defer) await new Promise<void>(resolve => { runtime.__quick.release = resolve; });
            return original(command, args);
        };
    });
}
const rows = (page: Page) => page.locator('.zabbix-problems tbody tr');
const selectAll = (page: Page) => page.getByRole('checkbox', { name: 'Seleccionar todos los problemas visibles', exact: true });
const selection = (page: Page) => page.locator('.zabbix-selection');
const dialog = (page: Page) => page.getByRole('dialog');
async function updates(page: Page) { return page.evaluate(() => (window as unknown as { __quick: Review }).__quick.calls.filter(call => call.command === 'zabbix_update_problems')); }
async function shot(page: Page, name: string) { await page.locator('.toast:not(.error) button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click())); await page.screenshot({ path: resolve(`../dev/evidence/quick-1.3/${name}.png`), animations: 'disabled' }); }

test('filtered select-all, indeterminate, shift range, refresh and hidden selections', async ({ page }) => {
    await start(page);
    const top = (await page.locator('.zabbix-problems').boundingBox())!.y;
    await page.getByRole('textbox', { name: 'Filtrar por host…' }).fill('web-02');
    await expect(rows(page)).toHaveCount(4);
    await selectAll(page).check();
    await expect(selection(page)).toContainText('4 seleccionados');
    expect((await page.locator('.zabbix-problems').boundingBox())!.y).toBe(top);
    await rows(page).first().getByRole('checkbox').uncheck();
    await expect(selectAll(page)).toBeChecked({ indeterminate: true });
    await selection(page).getByRole('button', { name: 'Reconocer', exact: true }).click();
    await expect(dialog(page)).toContainText('3 problemas en: Zabbix A, Zabbix B');
    await dialog(page).getByRole('button', { name: 'Reconocer 3 problemas', exact: true }).click();
    expect((await updates(page)).map(call => call.args)).toEqual([
        { serverId: 'zabbix-a', eventids: ['02'], update: { acknowledge: true, close: false, message: null } },
        { serverId: 'zabbix-b', eventids: ['11', '12'], update: { acknowledge: true, close: false, message: null } },
    ]);
    await page.getByRole('textbox', { name: 'Filtrar por host…' }).fill('');
    await rows(page).first().getByRole('checkbox').check();
    await rows(page).nth(3).getByRole('checkbox').click({ modifiers: ['Shift'] });
    await expect(selection(page)).toContainText('4 seleccionados');
    await page.getByRole('button', { name: 'Actualizar', exact: true }).click();
    await expect(selection(page)).toContainText('4 seleccionados');
    await page.getByRole('textbox', { name: 'Filtrar por host…' }).fill('web-01');
    await expect(selection(page)).toContainText('2 seleccionados');
    await page.getByRole('textbox', { name: 'Filtrar por host…' }).fill('');
    await expect(selection(page)).toContainText('2 seleccionados');
    await page.getByRole('button', { name: 'Zabbix A 3', exact: true }).click();
    await expect(selection(page)).toContainText('1 seleccionado');
    await page.getByRole('combobox', { name: 'Severidad', exact: true }).selectOption('2');
    await expect(selection(page)).toHaveClass(/selection-hidden/);
});

test('selection uses server and event together, and removes vanished problems', async ({ page }) => {
    await start(page);
    await page.evaluate(async () => {
        const source = '/src/stores/operations.ts'; const { useOperations } = await import(source);
        const o = useOperations();
        o.problems[1].problems[0].eventid = o.problems[0].problems[0].eventid;
    });
    await rows(page).first().getByRole('checkbox').check();
    await expect(rows(page).nth(3).getByRole('checkbox')).not.toBeChecked();
    await rows(page).nth(3).getByRole('checkbox').check();
    await expect(selection(page)).toContainText('2 seleccionados');
    await page.evaluate(async () => { const source = '/src/stores/operations.ts'; const { useOperations } = await import(source); useOperations().problems[0].problems.shift(); });
    await expect(selection(page)).toContainText('1 seleccionado');
    await expect(rows(page).nth(2).getByRole('checkbox')).toBeChecked();
});

for (const acknowledgeOthers of [false, true]) test(`mixed manual-close permissions; acknowledge others ${acknowledgeOthers}`, async ({ page }) => {
    await start(page); await selectAll(page).check();
    await selection(page).getByRole('button', { name: 'Cerrar problemas', exact: true }).click();
    await expect(dialog(page)).toContainText('6 problemas en: Zabbix A, Zabbix B');
    await expect(dialog(page)).toContainText('Se cerrarán 4 problemas.');
    await expect(dialog(page)).toContainText('2 problemas no se pueden cerrar: sus triggers no tienen «Permitir cierre manual».');
    await expect(dialog(page).getByRole('checkbox', { name: 'Reconocer también', exact: true })).toBeChecked();
    await expect(dialog(page).getByRole('checkbox', { name: 'Reconocer los que no se pueden cerrar', exact: true })).not.toBeChecked();
    await dialog(page).getByRole('checkbox', { name: 'Reconocer los que no se pueden cerrar', exact: true }).setChecked(acknowledgeOthers);
    await dialog(page).getByLabel('Mensaje (opcional)', { exact: true }).fill('Operación de prueba');
    await expect(dialog(page).getByRole('button', { name: 'Cerrar 4 problemas', exact: true })).toHaveClass(/p-button-danger/);
    await dialog(page).getByRole('button', { name: 'Cerrar 4 problemas', exact: true }).click();
    await expect(dialog(page)).toHaveCount(0);
    await expect(rows(page).filter({ hasText: 'Cerrando…' })).toHaveCount(4);
    for (const checkbox of await rows(page).filter({ hasText: 'Cerrando…' }).getByRole('checkbox').all()) await expect(checkbox).toBeDisabled();
    const calls = await updates(page);
    expect(calls).toHaveLength(acknowledgeOthers ? 4 : 2);
    for (const call of calls) expect(call.args.update).toEqual({ acknowledge: true, close: (call.args.eventids as string[]).length === 2, message: 'Operación de prueba' });
    if (!acknowledgeOthers) await expect(selection(page)).toContainText('2 seleccionados');
    else await expect(selection(page)).toHaveClass(/selection-hidden/);
    await expect(rows(page)).toHaveCount(2);
    await expect(page.locator('.zabbix-result')).toContainText(`Procesados: ${acknowledgeOthers ? 6 : 4}. Fallidos: 0.`);
});

test('single-row dialog, no closable problems and close without acknowledge', async ({ page }) => {
    await start(page);
    await rows(page).nth(1).getByRole('button', { name: 'Cerrar problema', exact: true }).click();
    await expect(dialog(page)).toContainText('1 problema no se puede cerrar: su trigger');
    await expect(dialog(page).getByRole('button', { name: 'Cerrar 0 problemas', exact: true })).toBeDisabled();
    await dialog(page).getByRole('checkbox', { name: 'Reconocer los que no se pueden cerrar', exact: true }).check();
    await expect(dialog(page).getByRole('button', { name: 'Cerrar 0 problemas', exact: true })).toBeDisabled();
    await page.keyboard.press('Escape');
    await rows(page).first().getByRole('button', { name: 'Cerrar problema', exact: true }).click();
    await dialog(page).getByRole('checkbox', { name: 'Reconocer también', exact: true }).uncheck();
    await dialog(page).getByRole('button', { name: 'Cerrar 1 problema', exact: true }).click();
    expect((await updates(page))[0]!.args).toEqual({ serverId: 'zabbix-a', eventids: ['00'], update: { close: true, acknowledge: false, message: null } });
});

for (const failure of ['server', 'partial']) test(`keeps only failures selected: ${failure}`, async ({ page }) => {
    await start(page, 'zabbix', `&zabbixFailure=${failure}`);
    await selectAll(page).check();
    await selection(page).getByRole('button', { name: 'Reconocer', exact: true }).click();
    await dialog(page).getByRole('button', { name: 'Reconocer 6 problemas', exact: true }).click();
    const expected = failure === 'server' ? 3 : 1;
    await expect(selection(page)).toContainText(`${expected} seleccionado${expected === 1 ? '' : 's'}`);
    await expect(rows(page).getByRole('checkbox').and(page.locator(':checked'))).toHaveCount(expected);
    await expect(page.locator('.zabbix-result')).toContainText(`Procesados: ${6 - expected}. Fallidos: ${expected}.`);
    await expect(page.locator('.zabbix-result')).toContainText(failure === 'server' ? 'Servicio sin respuesta · Zabbix B: Zabbix B no responde' : 'Carga elevada · Zabbix A: No permissions to acknowledge problem.');
    expect(await updates(page)).toHaveLength(2);
    if (failure === 'server') await shot(page, 'zabbix-server-failure');
});

test('busy submission is sent once and blocks Escape, cancel and the close button', async ({ page }) => {
    await start(page); await rows(page).first().getByRole('button', { name: 'Reconocer', exact: true }).click();
    await page.evaluate(() => { (window as unknown as { __quick: Review }).__quick.defer = true; });
    const confirm = dialog(page).getByRole('button', { name: 'Reconocer 1 problema', exact: true });
    await confirm.focus(); await page.keyboard.press('Enter'); await page.keyboard.press('Enter');
    await expect(confirm).toBeDisabled(); await expect(confirm).toContainText('Reconocer 1 problema');
    await expect(dialog(page).getByRole('button', { name: 'Cancelar', exact: true })).toBeDisabled();
    await expect(dialog(page).getByRole('button', { name: 'Cerrar', exact: true })).toHaveCount(0);
    await page.keyboard.press('Escape'); await expect(dialog(page)).toBeVisible();
    expect(await updates(page)).toHaveLength(1);
    await page.evaluate(() => { (window as unknown as { __quick: Review }).__quick.release!(); });
    await expect(dialog(page)).toHaveCount(0);
});

async function terminal(page: Page) {
    await page.getByRole('button', { name: 'Terminal local', exact: true }).click();
    await expect(page.locator('.terminal-state')).toHaveCount(0);
    await expect(page.locator('.xterm-rows')).toContainText('Sesión de demostración');
    await page.locator('.xterm-helper-textarea').focus();
}

test('Ctrl W closes ordinary tabs, leaves last Hosts unchanged, and ignores repeats', async ({ page }) => {
    await start(page, 'hosts');
    const initialId = await page.getByRole('tab', { name: 'Hosts', exact: true }).getAttribute('aria-controls');
    await page.keyboard.press('Control+w');
    await expect(page.getByRole('tab', { name: 'Hosts', exact: true })).toHaveAttribute('aria-controls', initialId!);
    await page.getByRole('button', { name: 'Ajustes', exact: true }).first().click();
    await page.getByRole('heading', { name: 'Ajustes', level: 1, exact: true }).waitFor();
    await expect(page.getByRole('button', { name: 'Cerrar pestaña Ajustes', exact: true })).toHaveAttribute('title', /Ctrl W \/ Ctrl Mayús W/);
    expect(await page.evaluate(() => !window.dispatchEvent(new KeyboardEvent('keydown', { key: 'w', ctrlKey: true, repeat: true, cancelable: true })))).toBe(true);
    await expect(page.getByRole('tab', { name: 'Ajustes', exact: true })).toBeVisible();
    await page.keyboard.press('Control+w'); await expect(page.getByRole('tab', { name: 'Ajustes', exact: true })).toHaveCount(0);
});

test('dirty editor uses the same confirmation as the X', async ({ page }) => {
    await start(page, 'sftp');
    await page.getByRole('region', { name: 'Panel derecho' }).getByRole('button', { name: 'config.json', exact: true }).dblclick();
    const content = page.locator('.editor-view .cm-content').first(); await content.click(); await page.keyboard.insertText('dirty');
    await expect(page.locator('.editor-status')).toContainText('Cambios sin guardar');
    await page.keyboard.press('Control+w'); await expect(dialog(page)).toBeVisible();
    await expect(dialog(page)).toContainText('config.json');
    await dialog(page).getByRole('button', { name: 'Cancelar', exact: true }).click();
    await expect(content).toContainText('dirty');
    await page.keyboard.press('Control+Shift+w'); await dialog(page).getByRole('button', { name: 'Descartar y cerrar', exact: true }).click();
    await expect(page.locator('.editor-view')).toHaveCount(0);
});

test('terminal Ctrl W reaches the shell; Ctrl Shift W closes without sending W', async ({ page }) => {
    await start(page, 'hosts'); await terminal(page);
    await page.keyboard.press('Control+w');
    await expect(page.locator('.terminal-pane')).toBeVisible();
    await expect.poll(() => page.evaluate(() => (window as unknown as { __quick: Review }).__quick.calls.filter(call => call.command === 'terminal_write').map(call => call.args.data))).toContain('\u0017');
    const before = await page.evaluate(() => (window as unknown as { __quick: Review }).__quick.calls.filter(call => call.command === 'terminal_write').length);
    await page.keyboard.press('Control+Shift+w');
    await expect(page.locator('.terminal-pane')).toHaveCount(0);
    expect(await page.evaluate(() => (window as unknown as { __quick: Review }).__quick.calls.filter(call => call.command === 'terminal_write').length)).toBe(before);
});

test.describe('macOS', () => {
    test.use({ userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36' });
    test('Cmd W closes normal and terminal tabs without terminal input', async ({ page }) => {
        await start(page);
        await expect(page.getByRole('button', { name: 'Cerrar pestaña Zabbix', exact: true })).toHaveAttribute('title', /⌘ W/);
        await page.keyboard.press('Meta+w'); await expect(page.getByRole('tab', { name: 'Zabbix', exact: true })).toHaveCount(0);
        await terminal(page); await page.keyboard.press('Meta+w');
        await expect(page.locator('.terminal-pane')).toHaveCount(0);
        expect(await page.evaluate(() => (window as unknown as { __quick: Review }).__quick.calls.filter(call => call.command === 'terminal_write'))).toEqual([]);
    });
});

test('dialog, palette and locked vault prevent tab closing', async ({ page }) => {
    await start(page);
    await rows(page).first().getByRole('button', { name: 'Reconocer', exact: true }).click();
    await page.keyboard.press('Control+w'); await page.keyboard.press('Control+Shift+w');
    await expect(page.getByRole('tab', { name: 'Zabbix', exact: true })).toBeVisible(); await expect(dialog(page)).toBeVisible();
    await page.keyboard.press('Escape'); await page.keyboard.press('Control+k'); await expect(dialog(page)).toBeVisible();
    await page.keyboard.press('Control+w'); await expect(page.getByRole('tab', { name: 'Zabbix', exact: true })).toBeVisible();
    await page.keyboard.press('Escape'); await page.getByRole('button', { name: 'Bloquear bóveda', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Desbloquea tu bóveda' })).toBeVisible();
    const count = await page.getByRole('tab', { includeHidden: true }).count(); await page.keyboard.press('Control+w');
    await expect(page.getByRole('tab', { includeHidden: true })).toHaveCount(count);
});

for (const [theme, width, height] of [['dark', 1440, 900], ['light', 1440, 900], ['dark', 1100, 720], ['light', 1100, 720], ['dark', 768, 1024], ['light', 390, 844]] as const) {
    test(`About and bulk controls fit ${theme} ${width}`, async ({ page }) => {
        const errors: string[] = [], failed: string[] = [];
        page.on('pageerror', error => errors.push(error.message));
        page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
        page.on('requestfailed', request => failed.push(request.url()));
        page.on('response', response => { if (response.status() >= 400) failed.push(`${response.status()} ${response.url()}`); });
        await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme }); await start(page);
        if (width === 390) await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click();
        await selectAll(page).focus(); await page.keyboard.press('Space');
        await expect(selection(page)).toContainText('6 seleccionados');
        expect(await page.locator('.tab-panel:visible').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
        await shot(page, `zabbix-${theme}-${width}`);
        await selection(page).getByRole('button', { name: 'Cerrar problemas', exact: true }).focus(); await page.keyboard.press('Enter');
        await expect(dialog(page).getByRole('button', { name: 'Cerrar 4 problemas', exact: true })).toBeVisible();
        const box = await dialog(page).boundingBox(); expect(box!.x).toBeGreaterThanOrEqual(0); expect(box!.x + box!.width).toBeLessThanOrEqual(width);
        await shot(page, `close-dialog-${theme}-${width}`);
        await page.keyboard.press('Escape');
        await page.getByRole('button', { name: 'Ajustes', exact: true }).first().click();
        if (width === 390) await page.getByRole('combobox', { name: 'Sección de ajustes', exact: true }).selectOption('about');
        else await page.getByRole('button', { name: 'Acerca de', exact: true }).click();
        await expect(page.getByText('Kiitos es un producto de Zibuu Studios.', { exact: true })).toBeVisible();
        await expect(page.getByText('Hecho para tu infraestructura. Local, privado y sin cuenta.', { exact: true })).toBeVisible();
        const link = page.getByRole('link', { name: 'Abrir zibuu.net en el navegador', exact: true });
        await expect(link).toHaveText('zibuu.net');
        const brandCard = page.locator('.settings-card').filter({ has: page.locator('.about-brand') });
        expect(await brandCard.evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
        const linkBox = await link.boundingBox(); expect(linkBox!.x).toBeGreaterThanOrEqual(0); expect(linkBox!.x + linkBox!.width).toBeLessThanOrEqual(width);
        await link.focus(); await page.keyboard.press('Enter');
        expect(await page.evaluate(() => (window as unknown as { __quick: Review }).__quick.calls.find(call => call.command === 'plugin:opener|open_url')?.args.url)).toBe('https://zibuu.net/');
        expect(await page.locator('.tab-panel:visible').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
        await shot(page, `about-${theme}-${width}`);
        expect(errors).toEqual([]); expect(failed).toEqual([]);
    });
}

test('remote desktop keeps Ctrl W and closes with Ctrl Shift W', async ({ page }) => {
    await start(page, 'desktops');
    await page.getByTestId('desktop-studio').getByRole('button', { name: 'Abrir escritorio', exact: true }).click();
    await expect(page.getByTestId('vnc-screen-studio').getByRole('status')).toHaveText('Conectado');
    const canvas = page.getByTestId('vnc-screen-studio').locator('canvas');
    await canvas.click(); await page.keyboard.press('Control+w');
    await expect(canvas).toBeVisible();
    await expect.poll(() => page.evaluate(async () => {
        const state = await (window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string) => Promise<{ history: { input: { type: string; data: number[] }[] }[] }> } }).__TAURI_INTERNALS__.invoke('vnc_mock_state');
        return state.history[0]!.input.some(input => input.type === 'key' && input.data[1] === 1 && new DataView(new Uint8Array(input.data).buffer).getUint32(4) === 119);
    })).toBe(true);
    await page.keyboard.press('Control+Shift+w'); await expect(canvas).toHaveCount(0);
});

test('leaving Zabbix during an update keeps it busy, then closing, with its result', async ({ page }) => {
    await start(page);
    await rows(page).first().getByRole('button', { name: 'Cerrar problema', exact: true }).click();
    await page.evaluate(() => { (window as unknown as { __quick: Review }).__quick.defer = true; });
    await dialog(page).getByRole('button', { name: 'Cerrar 1 problema', exact: true }).click();
    // The palette also opens over a dialog: leave and come back.
    const go = (name: string) => page.locator('.module-rail button').filter({ hasText: name }).evaluate(button => (button as HTMLElement).click());
    await go('Hosts'); await expect(page.locator('.hosts-layout')).toBeVisible();
    await go('Zabbix'); await expect(rows(page).first()).toBeVisible();
    await expect(selectAll(page)).toBeDisabled();
    await expect(rows(page).first().getByRole('button', { name: 'Cerrar problema', exact: true })).toBeDisabled();
    await page.evaluate(() => { (window as unknown as { __quick: Review }).__quick.release!(); });
    await expect(rows(page).first()).toContainText('Cerrando…');
    await expect(page.locator('.zabbix-result')).toContainText('Procesados: 1. Fallidos: 0.');
    await go('Hosts'); await go('Zabbix');
    await expect(rows(page).first()).toContainText('Cerrando…');
    await expect(rows(page).first().getByRole('checkbox')).toBeDisabled();
    expect(await updates(page)).toHaveLength(1);
    await expect(rows(page)).toHaveCount(5, { timeout: 10_000 });
});
