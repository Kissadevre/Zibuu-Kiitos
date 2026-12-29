import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
import { assertVisualSystem } from './visual-system';

const evidence = resolve('..', 'dev', 'evidence', 'ui-1.2-e3');
const modules = ['hosts', 'keys', 'sftp', 'docker', 'system', 'minecraft', 'desktops', 'monitoring', 'zabbix', 'automations', 'settings', 'portable', 'tunnels', 'identities', 'known'];
const sections = ['security', 'backup', 'audit', 'appearance', 'terminal', 'general', 'about'];
const sectionLabels = ['Seguridad', 'Respaldo', 'Registro de acciones', 'Apariencia', 'Terminal', 'General', 'Acerca de'];
const sidebar = (page: Page) => page.locator('.context-sidebar');
async function collapse(page: Page) { await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click(); }
async function expand(page: Page) { await page.getByRole('button', { name: 'Expandir barra lateral', exact: true }).click(); }
async function dismissToasts(page: Page) { await page.locator('.toast:not(.error) button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click())); }
async function shot(page: Page, name: string) {
    await page.evaluate(() => document.fonts.ready);
    await dismissToasts(page);
    await page.screenshot({ path: resolve(evidence, `${name}.png`), animations: 'disabled' });
}
async function noOverflow(page: Page) {
    expect(await page.locator('.workspace-content').evaluate(el => el.scrollWidth > el.clientWidth)).toBe(false);
    expect(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)).toBe(false);
    expect(await page.locator('.p-button').evaluateAll(buttons => buttons.filter(button => button.getBoundingClientRect().width && button.scrollWidth > button.clientWidth + 2).map(button => button.textContent))).toEqual([]);
}
function runtime(page: Page) {
    const errors: string[] = [], failed: string[] = [], warnings: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); if (message.type() === 'warning' && message.text().includes('[Vue warn]')) warnings.push(message.text()); });
    page.on('requestfailed', request => failed.push(request.url()));
    page.on('response', response => { if (response.status() >= 400) failed.push(`${response.status()} ${response.url()}`); });
    return () => { expect(errors).toEqual([]); expect(failed).toEqual([]); expect(warnings).toEqual([]); };
}
async function emptyData(page: Page) {
    // Only mock IPC results change; render the same production components.
    await page.evaluate(async () => {
        const source = '/src/api/index.ts';
        const api = await import(source);
        for (const entity of [api.hosts, api.groups, api.identities, api.keys, api.knownHosts, api.forwards, api.automations, api.monitors, api.vnc]) entity.list = async () => [];
        api.forwards.status = api.vnc.mosaics = api.zabbix.servers = api.zabbix.problems = async () => [];
        const workspaceSource = '/src/stores/workspace.ts', operationsSource = '/src/stores/operations.ts';
        const { useWorkspace } = await import(workspaceSource), { useOperations } = await import(operationsSource);
        await useWorkspace().refresh();
        await useOperations().refresh();
    });
}

for (const colorScheme of ['dark', 'light'] as const) {
    for (const viewport of [{ width: 1440, height: 900 }, { width: 1100, height: 720 }]) {
        const variant = `${colorScheme}-${viewport.width}x${viewport.height}`;
        test.describe(`navigation ${variant}`, () => {
            test.use({ colorScheme, viewport });
            test('every module and settings section use one navigation surface in both sidebar states', async ({ page }) => {
                test.setTimeout(90000);
                const clean = runtime(page);
                for (const module of modules) {
                    await page.goto(`/?scenario=workspace#/${module}`);
                    await expect(page.locator('.workspace-content h1').first()).toBeVisible();
                    for (const chart of await page.locator('.metric-chart-container').all()) await expect(chart).toHaveAttribute('aria-busy', 'false');
                    await assertVisualSystem(page, module);
                    await noOverflow(page);
                    await shot(page, `${module}-${variant}-open`);
                    if (['docker', 'system', 'zabbix', 'automations'].includes(module)) {
                        const label = { docker: 'Host de Docker', system: 'Host de Sistema', zabbix: 'Servidor', automations: 'Automatización' }[module]!;
                        await expect(page.locator('.workspace-content').getByRole('combobox', { name: label, exact: true })).toHaveCount(0);
                        await collapse(page);
                        await expect(page.locator('.workspace-content').getByRole('combobox', { name: label, exact: true })).toBeVisible();
                    } else {
                        if (module === 'desktops') await expect(page.locator('.vnc-sections')).toHaveCount(0);
                        await collapse(page);
                        if (module === 'desktops') await expect(page.locator('.vnc-sections')).toBeVisible();
                    }
                    await noOverflow(page);
                    await shot(page, `${module}-${variant}-collapsed`);
                    await expand(page);
                    await expect(sidebar(page)).toBeVisible();
                }
                await page.goto('/?scenario=workspace#/settings');
                for (let i = 0; i < sections.length; i++) {
                    await sidebar(page).getByRole('button', { name: sectionLabels[i], exact: true }).click();
                    await expect(sidebar(page).getByRole('button', { name: sectionLabels[i], exact: true })).toHaveAttribute('aria-current', 'page');
                    await expect(page.locator('.settings-nav')).toHaveCount(0);
                    if (sections[i] === 'audit') {
                        await expect(page.locator('.action-log')).toBeVisible();
                        const width = await page.locator('.action-log').evaluate(el => el.getBoundingClientRect().width);
                        expect(width).toBe(await page.locator('.settings-layout').evaluate(el => el.getBoundingClientRect().width));
                    } else {
                        await expect(page.locator('.settings-groups > .settings-card')).toHaveCount(sections[i] === 'general' ? 3 : 2);
                        const cards = await page.locator('.settings-groups > .settings-card').evaluateAll(nodes => nodes.map(el => { const box = el.getBoundingClientRect(); return { x: box.x, y: box.y, width: box.width }; }));
                        expect(cards[0]!.width).toBeCloseTo(cards[1]!.width, 1);
                        if (viewport.width <= 1190) expect(cards[1]!.y).toBeGreaterThan(cards[0]!.y);
                        else expect(cards[1]!.y).toBe(cards[0]!.y);
                    }
                    await noOverflow(page);
                    await assertVisualSystem(page, `settings-${sections[i]}`);
                    await shot(page, `settings-${sections[i]}-${variant}-open`);
                    await collapse(page);
                    const picker = page.getByRole('combobox', { name: 'Sección de ajustes', exact: true });
                    await expect(picker).toHaveValue(sections[i]!);
                    // Keyboard switching keeps the same selection when the sidebar returns.
                    await picker.selectOption(sections[(i + 1) % sections.length]!);
                    await picker.selectOption(sections[i]!);
                    await shot(page, `settings-${sections[i]}-${variant}-collapsed`);
                    await expand(page);
                    await expect(sidebar(page).getByRole('button', { name: sectionLabels[i], exact: true })).toHaveAttribute('aria-current', 'page');
                }
                await sidebar(page).getByRole('button', { name: 'Importar y exportar', exact: true }).click();
                for (const name of ['Túneles', 'Identidades', 'Hosts conocidos', 'Importar y exportar']) {
                    await expect(sidebar(page).getByRole('button', { name: new RegExp(`^${name}`) })).toHaveCount(1);
                    await sidebar(page).getByRole('button', { name: new RegExp(`^${name}`) }).click();
                    await expect(sidebar(page).getByRole('button', { name: new RegExp(`^${name}`) })).toHaveAttribute('aria-current', 'page');
                }
                clean();
            });

            test('flow navigation asks before discarding and synchronizes save, new, delete and fallback', async ({ page }) => {
                const clean = runtime(page);
                await page.goto('/?scenario=workspace#/automations');
                const name = page.getByRole('textbox', { name: 'Nombre', exact: true });
                await expect(name).toHaveValue('Desplegar web');
                await name.fill('Borrador sin guardar');
                const next = sidebar(page).getByRole('button', { name: 'Revisar servicios', exact: true });
                await next.focus(); await page.keyboard.press('Enter');
                const dialog = page.getByRole('dialog', { name: 'Cambios sin guardar', exact: true });
                await expect(dialog).toBeVisible();
                await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
                await expect(name).toHaveValue('Borrador sin guardar');
                await expect(next).toBeFocused();
                await next.click(); await page.keyboard.press('Escape');
                await expect(name).toHaveValue('Borrador sin guardar');
                await next.click(); await dialog.getByRole('button', { name: 'Descartar cambios', exact: true }).click();
                await expect(name).toHaveValue('Revisar servicios');
                await expect(next).toHaveAttribute('aria-current', 'page');
                await collapse(page);
                const picker = page.getByRole('combobox', { name: 'Automatización', exact: true });
                await expect(picker).toHaveValue('check-services');
                await name.fill('Otro borrador');
                await picker.selectOption('deploy-web');
                await expect(picker).toHaveValue('check-services');
                await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
                await expect(name).toHaveValue('Otro borrador');
                await picker.selectOption('deploy-web');
                await dialog.getByRole('button', { name: 'Descartar cambios', exact: true }).click();
                await expect(name).toHaveValue('Desplegar web');
                await name.fill('Despliegue guardado');
                await page.getByRole('button', { name: 'Guardar', exact: true }).click();
                await expect(picker.locator('option:checked')).toHaveText('Despliegue guardado');
                await expand(page);
                await expect(sidebar(page).getByRole('button', { name: 'Despliegue guardado', exact: true })).toHaveAttribute('aria-current', 'page');
                await name.fill('Cambio pendiente');
                await page.getByRole('button', { name: 'Nueva automatización', exact: true }).click();
                await expect(dialog).toBeVisible();
                await dialog.getByRole('button', { name: 'Descartar cambios', exact: true }).click();
                await expect(name).toBeEmpty();
                await name.fill('Flujo nuevo');
                await page.getByRole('button', { name: 'Crear', exact: true }).click();
                await expect(sidebar(page).getByRole('button', { name: 'Flujo nuevo', exact: true })).toBeVisible();
                await page.getByRole('button', { name: 'Borrar', exact: true }).click();
                await page.getByRole('dialog').getByRole('button', { name: 'Borrar', exact: true }).click();
                await expect(sidebar(page).getByRole('button', { name: 'Flujo nuevo', exact: true })).toHaveCount(0);
                await expect(name).toHaveValue('Despliegue guardado');
                clean();
            });

            test('empty data, locked vault and first run keep navigation and fallback reachable', async ({ page }) => {
                test.setTimeout(60000);
                const clean = runtime(page);
                for (const scenario of ['', 'locked']) {
                    await page.goto(`/?scenario=${scenario}`);
                    await expect(page.locator('.vault-screen')).toBeVisible();
                    await expect(page.locator('.app-shell')).not.toBeVisible();
                    await expect(page.getByRole('tab')).toHaveCount(0);
                    await shot(page, `${scenario || 'first-run'}-${variant}`);
                }
                await page.goto('/?scenario=workspace#/hosts');
                await expect(page.locator('.hosts-layout')).toBeVisible();
                await emptyData(page);
                for (const module of ['automations', 'docker', 'system', 'desktops', 'zabbix', 'settings', 'tunnels', 'identities', 'known', 'portable']) {
                    await page.evaluate(module => { window.location.hash = `/${module}`; }, module);
                    await expect(page.locator('.workspace-content h1').first()).toBeVisible();
                    await noOverflow(page);
                    await shot(page, `empty-${module}-${variant}-open`);
                    await collapse(page);
                    await noOverflow(page);
                    await shot(page, `empty-${module}-${variant}-collapsed`);
                    await expand(page);
                }
                clean();
            });
        });
    }
}

test('overflowing tabs preserve height, module icons, wheel scrolling, keyboard focus and active visibility', async ({ page }) => {
    const clean = runtime(page);
    await page.goto('/?scenario=workspace#/hosts');
    for (const module of ['keys', 'sftp', 'docker', 'system', 'minecraft', 'desktops', 'monitoring', 'zabbix', 'automations', 'settings', 'portable', 'tunnels', 'identities', 'known']) {
        await page.evaluate(module => { window.location.hash = `/${module}`; }, module);
        await expect(page.locator('.workspace-content h1').first()).toBeVisible();
        const selected = page.locator('.workspace-tabs [role=tab][aria-selected=true]');
        if (module === 'zabbix') await expect(selected.locator('.zabbix-icon')).toBeVisible();
        else {
            const expected = { sftp: 'folder', system: 'sliders-horizontal', monitoring: 'activity', automations: 'workflow', tunnels: 'cable', identities: 'users-round', known: 'shield-check', portable: 'arrow-left-right' }[module];
            if (expected) await expect(selected.locator(`svg.lucide-${expected}`)).toBeVisible();
        }
    }
    const strip = page.locator('.workspace-tabs');
    expect(await strip.evaluate(el => el.scrollWidth > el.clientWidth)).toBe(true);
    await expect(strip).toHaveCSS('scrollbar-width', 'none');
    const visible = async () => expect.poll(() => strip.evaluate(el => {
        const active = el.querySelector('.workspace-tab.selected')!.getBoundingClientRect(), rect = el.getBoundingClientRect();
        return active.left >= rect.left - 1 && active.right <= rect.right + 1;
    })).toBe(true);
    await visible();
    for (const width of [1100, 1440]) {
        await page.setViewportSize({ width, height: width === 1100 ? 720 : 900 });
        await collapse(page); await visible();
        await expect(page.getByRole('button', { name: 'Expandir barra lateral', exact: true })).toBeInViewport();
        await expand(page); await visible();
        await expect(page.locator('.new-tab')).toBeInViewport({ ratio: 1 });
        expect(await strip.locator('.workspace-tab').evaluateAll(nodes => nodes.every(el => el.getBoundingClientRect().height >= 40))).toBe(true);
    }
    const current = strip.getByRole('tab', { selected: true });
    await current.focus(); await page.keyboard.press('Home');
    await expect(strip.getByRole('tab', { name: 'Hosts', exact: true })).toBeFocused();
    await visible();
    await page.keyboard.press('ArrowRight');
    await expect(strip.getByRole('tab', { name: 'Llaves', exact: true })).toBeFocused();
    await expect(strip.getByRole('tab', { name: 'Llaves', exact: true })).toHaveCSS('outline-style', 'solid');
    await page.keyboard.press('End'); await visible();
    const before = await strip.evaluate(el => el.scrollLeft);
    await strip.hover(); await page.mouse.wheel(0, -400);
    await expect.poll(() => strip.evaluate(el => el.scrollLeft)).toBeLessThan(before);
    await page.screenshot({ path: resolve(evidence, 'tabs-overflow.png') });
    clean();
});

test('sidebar and collapsed selectors preserve host, server and desktop section selections', async ({ page }) => {
    const clean = runtime(page);
    for (const [module, label] of [['docker', 'Host de Docker'], ['system', 'Host de Sistema']]) {
        await page.goto(`/?scenario=workspace#/${module}`);
        await sidebar(page).getByRole('button', { name: 'api-01', exact: true }).click();
        await expect(sidebar(page).getByRole('button', { name: 'api-01', exact: true })).toHaveClass(/selected/);
        await collapse(page);
        const host = page.getByRole('combobox', { name: label, exact: true });
        await expect(host).toHaveValue('api-01');
        await host.selectOption('web-01');
        await expand(page);
        await expect(sidebar(page).getByRole('button', { name: 'web-01', exact: true })).toHaveClass(/selected/);
    }
    await page.goto('/?scenario=workspace#/zabbix');
    await sidebar(page).getByRole('button', { name: /^Zabbix B/ }).click();
    await collapse(page);
    const server = page.getByRole('combobox', { name: 'Servidor', exact: true });
    await expect(server).toHaveValue('zabbix-b');
    await server.selectOption('zabbix-a');
    await expand(page);
    await expect(sidebar(page).getByRole('button', { name: /^Zabbix A/ })).toHaveClass(/selected/);
    await page.goto('/?scenario=workspace#/desktops');
    await sidebar(page).getByRole('button', { name: /^Mosaicos/ }).click();
    await expect(page.getByRole('heading', { name: 'Mosaicos', exact: true })).toBeVisible();
    await collapse(page);
    await expect(page.locator('.vnc-sections .selected')).toContainText('Mosaicos');
    await page.locator('.vnc-sections').getByRole('button', { name: /^Escritorios/ }).click();
    await expand(page);
    await expect(sidebar(page).getByRole('button', { name: /^Escritorios/ })).toHaveClass(/selected/);
    clean();
});

for (const viewport of [{ width: 768, height: 1024 }, { width: 390, height: 844 }]) {
    test(`settings fallback keyboard access ${viewport.width}x${viewport.height}`, async ({ page }) => {
        await page.setViewportSize(viewport);
        await page.goto('/?scenario=workspace#/settings');
        await collapse(page);
        const picker = page.getByRole('combobox', { name: 'Sección de ajustes', exact: true });
        await picker.focus(); await page.keyboard.press('End'); await page.keyboard.press('Enter');
        await expect(picker).toHaveValue('about');
        await expect(page.getByRole('button', { name: 'Copiar diagnóstico', exact: true })).toBeVisible();
        await noOverflow(page);
        await shot(page, `settings-fallback-${viewport.width}x${viewport.height}`);
    });
}
