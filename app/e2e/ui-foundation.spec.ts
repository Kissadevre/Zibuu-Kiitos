import { test, expect, type Locator } from '@playwright/test';
import { resolve } from 'node:path';

const evidence = resolve('..', 'dev', 'evidence', 'ui-1.2-e1');
const viewports = [{ width: 1440, height: 900 }, { width: 1100, height: 720 }];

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
                const save = dialog.getByRole('button', { name: 'Guardar', exact: true });
                await save.focus();
                await page.keyboard.press('Enter');
                await expect(save).toBeDisabled();
                await expect(save).toHaveAttribute('aria-busy', 'true');
                await expect(save.locator('.ui-button-spinner')).toBeVisible();
                await expect(save).toHaveText('Guardar');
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
                        const save = dialog.getByRole('button', { name: 'Guardar', exact: true });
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
                    await page.screenshot({ animations: 'disabled', path: resolve(evidence, `dialog-${module}-${variant}.png`) });
                    await close.click();
                }
            });

            test('all module views render without horizontal page overflow or browser errors', async ({ page }) => {
                const errors: string[] = [], failed: string[] = [];
                page.on('pageerror', error => errors.push(error.message));
                page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
                page.on('requestfailed', request => failed.push(request.url()));
                page.on('response', response => { if (response.status() >= 400) failed.push(response.url()); });
                for (const module of ['hosts', 'keys', 'sftp', 'docker', 'system', 'minecraft', 'desktops', 'monitoring', 'zabbix', 'automations', 'settings', 'portable', 'tunnels', 'identities', 'known']) {
                    await page.goto(`/?scenario=workspace#/${module}`);
                    await expect(page.locator('.workspace-content h1').first()).toBeVisible();
                    await page.evaluate(() => document.fonts.ready);
                    for (const chart of await page.locator('.metric-chart-container').all()) await expect(chart).toHaveAttribute('aria-busy', 'false');
                    expect(await page.locator('.p-button').evaluateAll(buttons => buttons.filter(button => button.getBoundingClientRect().width > 0 && button.scrollWidth > button.clientWidth + 2).map(button => button.textContent)), module).toEqual([]);
                    expect(await page.locator('.workspace-content').evaluate(element => element.scrollWidth <= element.clientWidth), module).toBe(true);
                    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), module).toBe(true);
                    await page.screenshot({ animations: 'disabled', path: resolve(evidence, `${module}-${variant}.png`) });
                }
                expect(errors).toEqual([]);
                expect(failed).toEqual([]);
            });
        });
    }
}
