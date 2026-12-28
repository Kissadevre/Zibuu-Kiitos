import playwrightConfig from '../playwright.config';
import { test, expect, type Locator } from '@playwright/test';
import { resolve } from 'node:path';
import { assertVisualSystem, visualViolations } from './visual-system';

// Use the display supplied by xvfb-run even when the desktop session is Wayland.
test.use({ launchOptions: { ...playwrightConfig.use?.launchOptions, args: [...(playwrightConfig.use?.launchOptions?.args || []), '--ozone-platform=x11'] } });

const evidence = resolve('..', 'dev', 'evidence', 'ui-1.2-e2');
const viewports = [{ width: 1440, height: 900 }, { width: 1100, height: 720 }];

// Allow only a layout-unit rounding error after dialog animations settle.
async function fixedControl(control: Locator, size = 36) {
    await expect(control).toHaveCSS('min-height', `${size}px`);
    await expect.poll(async () => Math.abs((await control.boundingBox())!.height - size)).toBeLessThanOrEqual(1 / 64);
}

async function defaultButton(button: Locator) {
    await expect(button).toHaveCSS('font-size', '13px');
    await expect(button).toHaveCSS('height', '36px');
}

for (const colorScheme of ['dark', 'light'] as const) {
    for (const viewport of viewports) {
        const variant = `${colorScheme}-${viewport.width}x${viewport.height}`;
        test.describe(variant, () => {
            test.use({ colorScheme, viewport });

            test('slow save blocks duplicate activation and restores keyboard use after failure', async ({ page }) => {
                const errors: string[] = [];
                page.on('pageerror', error => errors.push(error.message));
                page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
                await page.goto('/?scenario=workspace#/hosts');
                await page.getByRole('button', { name: 'Nuevo host', exact: true }).click();
                const dialog = page.getByRole('dialog', { name: 'Nuevo host', exact: true });
                await dialog.getByRole('button', { name: 'Cerrar', exact: true }).click({ trial: true });
                await dialog.getByRole('textbox', { name: 'Nombre', exact: true }).fill('Guardado lento');
                await dialog.getByRole('textbox', { name: 'Dirección', exact: true }).fill('example.test');
                await page.evaluate(async () => {
                    const source = '/src/api/index.ts';
                    const { hosts } = await import(source);
                    const state = { calls: 0, reject: undefined as (() => void) | undefined };
                    Object.assign(window, { __uiSave: state });
                    hosts.save = () => {
                        state.calls++;
                        return new Promise((_, reject) => { state.reject = () => reject(new Error('Fallo ficticio')); });
                    };
                });
                const save = dialog.getByRole('button', { name: 'Crear', exact: true });
                await save.focus();
                await page.keyboard.press('Enter');
                await expect(save).toBeDisabled();
                await expect(save).toHaveAttribute('aria-busy', 'true');
                await expect(save.locator('.ui-button-spinner')).toBeVisible();
                await expect(save).toHaveText('Crear');
                await defaultButton(save);
                const box = (await save.boundingBox())!;
                await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
                await page.keyboard.press('Enter');
                expect(await page.evaluate(() => (window as unknown as { __uiSave: { calls: number } }).__uiSave.calls)).toBe(1);
                await page.emulateMedia({ reducedMotion: 'reduce' });
                await expect(save.locator('.ui-button-spinner')).toHaveCSS('animation-name', 'none');
                await page.screenshot({ animations: 'disabled', path: resolve(evidence, `slow-save-${variant}.png`) });
                await page.evaluate(() => (window as unknown as { __uiSave: { reject: () => void } }).__uiSave.reject());
                await expect(dialog.getByRole('alert')).toBeVisible();
                await expect(save).toBeEnabled();
                await expect(save).toBeFocused();
                await expect(save).not.toHaveAttribute('aria-busy', 'true');
                await expect(save.locator('.ui-button-spinner')).toHaveCount(0);
                await defaultButton(save);
                await page.keyboard.press('Tab');
                expect(await dialog.evaluate(element => element.contains(document.activeElement))).toBe(true);
                await page.keyboard.press('Escape');
                await expect(dialog).toHaveCount(0);
                expect(errors).toEqual([]);
            });

            test('computed button sizes, dialog actions and toast clearance', async ({ page }) => {
                const errors: string[] = [];
                page.on('pageerror', error => errors.push(error.message));
                page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
                await page.goto('/?scenario=workspace#/hosts');
                await expect(page.locator('html')).toHaveClass(colorScheme === 'dark' ? /dark/ : /^(?!.*dark)/);
                const create = page.getByRole('button', { name: 'Nuevo host', exact: true });
                await defaultButton(create);
                await create.click();
                let dialog = page.getByRole('dialog', { name: 'Nuevo host', exact: true });
                await expect(dialog).toBeVisible();
                await expect(dialog.locator('.p-button-primary')).toHaveCount(1);
                const close = dialog.getByRole('button', { name: 'Cerrar', exact: true });
                await expect(close).toHaveClass(/p-button-secondary/);
                await expect(close).toHaveClass(/p-button-text/);
                await expect(close).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
                // PrimeVue focuses the first field again when the opening ends.
                await expect(dialog).not.toHaveClass(/p-dialog-enter/);
                // Keyboard focus must remain visible after enabling the layer.
                await page.keyboard.press('Tab');
                await page.keyboard.press('Shift+Tab');
                await close.focus();
                await expect(close).toBeFocused();
                await expect(close).toHaveCSS('outline-style', 'solid');
                expect(await close.evaluate(element => element.matches(':focus-visible') &&
                    parseFloat(getComputedStyle(element).outlineWidth) > 0)).toBe(true);
                const cancel = dialog.getByRole('button', { name: 'Cancelar', exact: true });
                await defaultButton(cancel);
                expect(await cancel.evaluate(element => {
                    const probe = document.createElement('span');
                    probe.style.color = 'var(--ink)';
                    element.append(probe);
                    const matches = getComputedStyle(element).color === getComputedStyle(probe).color;
                    probe.remove();
                    return matches;
                })).toBe(true);
                await expect(dialog.locator('.p-dialog-footer')).toHaveCSS('padding-top', '16px');
                await close.click();
                await page.getByRole('button', { name: 'Monitoreo', exact: true }).first().click();
                await page.getByRole('button', { name: 'Nuevo monitor', exact: true }).click();
                dialog = page.getByRole('dialog', { name: 'Nuevo monitor', exact: true });
                await expect(dialog.locator('.p-button-primary')).toHaveCount(1);
                await expect(dialog.locator('.p-dialog-footer')).toHaveCSS('padding-top', '16px');
                for (const button of await dialog.locator('.p-dialog-footer button').all()) await defaultButton(button);
                // Invalid header syntax uses the actual error-notification path, without saving a monitor.
                await dialog.getByRole('textbox', { name: 'Cabeceras HTTP (secretas)', exact: true }).fill('Invalid header');
                await dialog.getByRole('button', { name: 'Probar', exact: true }).click();
                const toast = page.getByRole('alert').filter({ hasText: 'Revisa los campos' });
                await expect(toast).toBeVisible();
                const toastBox = await toast.boundingBox();
                const railBox = await page.locator('.module-rail').boundingBox();
                expect(toastBox).not.toBeNull();
                expect(toastBox!.x).toBeGreaterThanOrEqual(railBox!.x + railBox!.width);
                expect(toastBox!.x + toastBox!.width).toBeLessThan(viewport.width / 2);
                for (const button of await dialog.locator('.p-dialog-footer button').all()) {
                    const box = await button.boundingBox();
                    expect(box).not.toBeNull();
                    expect(box!.y + box!.height).toBeLessThanOrEqual(viewport.height);
                    expect(toastBox!.x < box!.x + box!.width && toastBox!.x + toastBox!.width > box!.x &&
                        toastBox!.y < box!.y + box!.height && toastBox!.y + toastBox!.height > box!.y).toBe(false);
                    await button.click({ trial: true });
                }
                await page.screenshot({ animations: 'disabled', path: resolve(evidence, `monitor-dialog-toast-${variant}.png`) });
                expect(errors).toEqual([]);
            });

            test('creation dialogs keep titles, close buttons and footer actions usable', async ({ page }) => {
                for (const [module, label] of [['hosts', 'Nuevo host'], ['keys', 'Generar llave'], ['minecraft', 'Añadir servidor'], ['desktops', 'Añadir escritorio'], ['monitoring', 'Nuevo monitor'], ['tunnels', 'Nuevo túnel'], ['identities', 'Crear']]) {
                    await page.goto(`/?scenario=workspace#/${module}`);
                    await page.getByRole('button', { name: label, exact: true }).click();
                    const dialog = page.getByRole('dialog');
                    const close = dialog.getByRole('button', { name: 'Cerrar', exact: true });
                    await close.click({ trial: true });
                    if (module === 'minecraft' || module === 'desktops') {
                        const save = dialog.getByRole('button', { name: 'Crear', exact: true });
                        await expect(save).toBeDisabled();
                        await expect(save).toHaveCSS('opacity', '0.5');
                        await dialog.getByRole('textbox').first().fill('Validación UI');
                        await dialog.getByRole('combobox', { name: 'Host SSH', exact: true }).selectOption('web-01');
                        await expect(save).toBeEnabled();
                    }
                    await expect(dialog.locator('.p-dialog-footer')).toHaveCSS('padding-top', '16px');
                    expect(await dialog.evaluate(element => element.scrollWidth <= element.clientWidth), module).toBe(true);
                    expect(await dialog.locator('button').evaluateAll(buttons => buttons.filter(button => button.scrollWidth > button.clientWidth + 2).map(button => button.textContent)), module).toEqual([]);
                    for (const button of await dialog.locator('.p-dialog-footer button').all()) await button.click({ trial: true });
                    const visual = await visualViolations(page);
                    expect(visual.contrastErrors, module).toEqual([]);
                    expect(visual.targetErrors, module).toEqual([]);
                    expect(visual.buttonErrors, module).toEqual([]);
                    await page.screenshot({ animations: 'disabled', path: resolve(evidence, `dialog-${module}-${variant}.png`) });
                    await close.click();
                }
            });

            test('rail, sidebar, groups and settings share selection styling', async ({ page }) => {
                await page.goto('/?scenario=workspace#/hosts');
                const expectedBackground = colorScheme === 'dark' ? 'rgb(25, 51, 75)' : 'rgb(217, 245, 255)';
                const expectedText = colorScheme === 'dark' ? 'rgb(116, 216, 255)' : 'rgb(23, 101, 133)';
                async function selected(element: Locator) {
                    await expect(element).toHaveCSS('background-color', expectedBackground);
                    await expect(element).toHaveCSS('color', expectedText);
                    await expect(element).toHaveCSS('font-weight', '600');
                }
                await selected(page.locator('.module-rail > button.active'));
                await selected(page.locator('.sidebar-item.selected').first());
                await page.locator('.group-label').filter({ hasText: /^Web/ }).click();
                await selected(page.locator('.group-line.selected'));
                expect((await visualViolations(page)).contrastErrors).toEqual([]);
                await page.getByRole('button', { name: 'Ajustes', exact: true }).first().click();
                await selected(page.locator('.context-sidebar .sidebar-item.selected'));
                await page.locator('.context-sidebar .sidebar-item.selected').hover();
                await selected(page.locator('.context-sidebar .sidebar-item.selected'));
            });

            test('terminal, editor and mosaic use the shared header and icon targets', async ({ page }) => {
                await page.goto('/?scenario=workspace#/hosts');
                await page.getByRole('button', { name: 'Terminal local', exact: true }).click();
                await expect(page.locator('.terminal-pane')).toBeVisible();
                await expect(page.locator('.terminal-state')).toHaveCount(0);
                await assertVisualSystem(page, 'terminal');
                await page.screenshot({ animations: 'disabled', path: resolve(evidence, `terminal-${variant}.png`) });
                await page.getByRole('button', { name: 'Dividir vertical', exact: true }).click();
                await page.getByRole('dialog').getByRole('button', { name: 'Dividir', exact: true }).click();
                await expect(page.locator('.terminal-pane')).toHaveCount(2);
                const targets = await visualViolations(page);
                expect(targets.targetErrors).toEqual([]);
                await page.goto('/?scenario=workspace&editorFixtures=1#/sftp');
                await page.getByRole('region', { name: 'Panel derecho' }).getByRole('button', { name: 'config.json', exact: true }).dblclick();
                await expect(page.locator('.editor-heading')).toBeVisible();
                await assertVisualSystem(page, 'editor');
                await page.screenshot({ animations: 'disabled', path: resolve(evidence, `editor-${variant}.png`) });
                await page.goto('/?scenario=workspace#/desktops');
                await page.locator('.context-sidebar').getByRole('button', { name: /^Mosaicos/ }).click();
                await page.getByTestId('mosaic-office').getByRole('button', { name: 'Abrir mosaico', exact: true }).click();
                await expect(page.locator('.vnc-status.connected')).toHaveCount(2);
                await assertVisualSystem(page, 'mosaic');
                await page.screenshot({ animations: 'disabled', path: resolve(evidence, `mosaic-${variant}.png`) });
            });

            test('native controls share appearance, preserve keyboard semantics and stay 36px in compact density', async ({ page }) => {
                await page.goto('/?scenario=workspace#/hosts');
                await page.getByRole('button', { name: 'Nuevo host', exact: true }).click();
                const dialog = page.getByRole('dialog');
                await expect(dialog).toBeVisible();
                // Wait for the dialog transition and its autofocus before taking
                // keyboard focus; fill/focus alone do not wait for stable geometry.
                await dialog.getByRole('button', { name: 'Cerrar', exact: true }).click({ trial: true });
                for (const select of await dialog.locator('select').all()) {
                    await expect(select).toHaveCSS('appearance', 'none');
                    await expect(select).toHaveCSS('height', '36px');
                    await expect(select).toHaveCSS('background-color', colorScheme === 'dark' ? 'rgb(8, 13, 34)' : 'rgb(255, 255, 255)');
                    await expect(select.locator('..')).toHaveClass(/select-control/);
                }
                const number = dialog.locator('input[type=number]').first();
                await expect(number).toHaveCSS('appearance', 'none');
                await expect(number).toHaveCSS('height', '36px');
                await number.fill('2222');
                await number.press('ArrowUp');
                await expect(number).toHaveValue('2223');
                const checkbox = dialog.locator('input[type=checkbox]').first();
                await checkbox.uncheck();
                await expect(checkbox).toHaveCSS('appearance', 'none');
                await expect(checkbox).toHaveCSS('background-color', colorScheme === 'dark' ? 'rgb(8, 13, 34)' : 'rgb(255, 255, 255)');
                await page.bringToFront();
                await checkbox.focus();
                await page.keyboard.press('Tab');
                await page.keyboard.press('Shift+Tab');
                await expect(checkbox).toBeFocused();
                await page.keyboard.press('Space');
                await expect(checkbox).toBeChecked();
                await expect(checkbox).toHaveCSS('outline-style', 'solid');
                await page.keyboard.press('Space');
                await expect(checkbox).not.toBeChecked();
                await dialog.getByRole('button', { name: 'Cerrar', exact: true }).click();
                await expect(dialog).toHaveCount(0);

                // Exercise native variants absent from the current forms, using
                // the same wrapper and stylesheet (no fake control behavior).
                await page.evaluate(() => {
                    const fixture = document.createElement('form');
                    fixture.id = 'native-controls-fixture';
                    fixture.className = 'card stack';
                    fixture.setAttribute('aria-label', 'Native control variants');
                    fixture.style.position = 'fixed';
                    fixture.style.inset = '80px 400px 80px 100px';
                    fixture.style.zIndex = '1000';
                    fixture.innerHTML = `<label class="field">Select<span class="select-control"><select aria-label="Select"><option value="a">Alpha</option><option value="b">Beta</option></select></span></label>
                        <label class="field">Multiple<span class="select-control"><select multiple size="3" aria-label="Multiple"><option value="a">Alpha</option><option value="b">Beta</option><option value="c">Gamma</option></select></span></label>
                        <label class="field">Sized<span class="select-control"><select size="3" aria-label="Sized"><option>Alpha</option><option>Beta</option><option>Gamma</option></select></span></label>
                        <label class="field">Search<input type="search" /></label>
                        <div class="docker-actions"><button class="p-button" type="button">Explicit compact</button></div>
                        <label class="check">First<input type="radio" name="variant" value="a" checked /></label>
                        <label class="check">Second<input type="radio" name="variant" value="b" /></label>
                        <label class="check">Disabled<input type="checkbox" disabled /></label>
                        <span class="select-control"><select aria-label="Disabled select" disabled><option>Disabled</option></select></span>`;
                    document.body.append(fixture);
                });
                const fixture = page.locator('#native-controls-fixture');
                const select = fixture.getByRole('combobox', { name: 'Select', exact: true });
                await select.focus();
                await page.keyboard.press('ArrowDown');
                await expect(select).toHaveValue('b');
                await expect(select).toHaveCSS('outline-style', 'solid');
                const multiple = fixture.getByRole('listbox', { name: 'Multiple' });
                await multiple.selectOption(['a', 'c']);
                await expect(multiple).toHaveValues(['a', 'c']);
                for (const listbox of await fixture.getByRole('listbox').all()) {
                    expect((await listbox.boundingBox())!.height).toBeGreaterThan(36);
                    expect(await listbox.locator('..').evaluate(element => getComputedStyle(element, '::after').content)).toBe('none');
                }
                const second = fixture.getByRole('radio', { name: 'Second' });
                await second.check();
                await expect(second).toBeChecked();
                await expect(fixture.getByRole('radio', { name: 'First' })).not.toBeChecked();
                for (const control of await fixture.locator('input, select').all()) await expect(control).toHaveCSS('appearance', 'none');
                await expect(fixture.getByRole('checkbox', { name: 'Disabled', exact: true })).toBeDisabled();
                await expect(fixture.getByRole('combobox', { name: 'Disabled select' })).toBeDisabled();
                await page.evaluate(async () => {
                    const source = '/src/theme/tokens.ts';
                    const { applyAppearance } = await import(source);
                    applyAppearance(document.documentElement.classList.contains('dark') ? 'dark' : 'light', 'compact');
                });
                await expect(page.locator('html')).toHaveAttribute('data-density', 'compact');
                await fixedControl(fixture.getByRole('button', { name: 'Explicit compact' }), 32);
                await fixedControl(select);
                await fixedControl(fixture.getByRole('searchbox'));
                await fixedControl(page.getByRole('button', { name: 'Nuevo host', exact: true }));
                await fixture.evaluate(element => element.remove());
                await page.getByRole('button', { name: 'Nuevo host', exact: true }).click();
                await expect(dialog).toBeVisible();
                for (const control of await dialog.locator('select, input[type=number]').all()) await fixedControl(control);
            });

            test('all module views render without horizontal page overflow or browser errors', async ({ page }) => {
                test.setTimeout(90_000); // Fifteen screens in one test.
                const errors: string[] = [], failed: string[] = [];
                page.on('pageerror', error => errors.push(error.message));
                page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
                page.on('requestfailed', request => failed.push(request.url()));
                page.on('response', response => { if (response.status() >= 400) failed.push(response.url()); });
                for (const module of ['hosts', 'keys', 'sftp', 'docker', 'system', 'minecraft', 'desktops', 'monitoring', 'zabbix', 'automations', 'settings', 'portable', 'tunnels', 'identities', 'known']) {
                    await page.goto(`/?scenario=workspace#/${module}`);
                    // Hash navigation may leave the previous async view visible
                    // briefly. Measure and hover only the requested module.
                    const titles: Record<string, string> = { hosts: 'Hosts', keys: 'Llaves SSH', sftp: 'SFTP', docker: 'Docker', system: 'Sistema', minecraft: 'Minecraft', desktops: 'Escritorios', monitoring: 'Monitoreo', zabbix: 'Zabbix', automations: 'Automatizaciones', settings: 'Ajustes', portable: 'Importar y exportar', tunnels: 'Túneles', identities: 'Identidades', known: 'Hosts conocidos' };
                    await expect(page.locator('.workspace-content h1').first()).toHaveText(titles[module]!);
                    await page.evaluate(() => document.fonts.ready);
                    for (const chart of await page.locator('.metric-chart-container').all()) await expect(chart).toHaveAttribute('aria-busy', 'false');
                    expect(await page.locator('.p-button').evaluateAll(buttons => buttons.filter(button => button.getBoundingClientRect().width > 0 && button.scrollWidth > button.clientWidth + 2).map(button => button.textContent)), module).toEqual([]);
                    expect(await page.locator('.workspace-content').evaluate(element => element.scrollWidth <= element.clientWidth), module).toBe(true);
                    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), module).toBe(true);
                    if (module === 'desktops') {
                        const danger = page.locator('.p-button-danger').first();
                        await expect(danger).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
                        await danger.hover();
                        await expect(danger).toHaveCSS('background-color', colorScheme === 'dark' ? 'rgb(56, 27, 42)' : 'rgb(252, 232, 237)');
                        await expect(danger).toHaveCSS('border-color', colorScheme === 'dark' ? 'rgb(42, 54, 87)' : 'rgb(216, 224, 238)');
                    }
                    await assertVisualSystem(page, module);
                    await page.screenshot({ animations: 'disabled', path: resolve(evidence, `${module}-${variant}.png`) });
                }
                expect(errors).toEqual([]);
                expect(failed).toEqual([]);
            });
        });
    }
}

for (const colorScheme of ['dark', 'light'] as const) {
    for (const viewport of [{ width: 1440, height: 900 }, { width: 1360, height: 860 }, { width: 1100, height: 720 }]) {
        test(`rail fits all modules ${colorScheme} ${viewport.width}x${viewport.height}`, async ({ page }) => {
            await page.setViewportSize(viewport);
            await page.emulateMedia({ colorScheme });
            await page.goto('/?scenario=workspace#/hosts');
            const rail = page.locator('.module-rail');
            await expect(rail.locator('button')).toHaveCount(11);
            expect(await rail.evaluate(element => element.scrollHeight <= element.clientHeight)).toBe(true);
            for (const item of await rail.locator('button').all()) {
                const box = (await item.boundingBox())!;
                const bounds = (await rail.boundingBox())!;
                expect(box.height).toBeLessThanOrEqual(52);
                expect(box.y).toBeGreaterThanOrEqual(bounds.y);
                expect(box.y + box.height).toBeLessThanOrEqual(bounds.y + bounds.height);
            }
            const flows = rail.getByRole('button', { name: 'Automatizaciones', exact: true });
            await expect(flows).toHaveText('Flujos');
            await expect(flows).toHaveAttribute('title', 'Automatizaciones');
            await rail.getByRole('button', { name: 'Ajustes', exact: true }).click({ trial: true });
            await page.screenshot({ animations: 'disabled', path: resolve(evidence, `rail-${colorScheme}-${viewport.width}x${viewport.height}.png`) });
            await page.setViewportSize({ width: viewport.width, height: 600 });
            expect(await rail.evaluate(element => element.offsetWidth - element.clientWidth - Math.round(parseFloat(getComputedStyle(element).borderRightWidth)))).toBe(0);
        });
    }
}
