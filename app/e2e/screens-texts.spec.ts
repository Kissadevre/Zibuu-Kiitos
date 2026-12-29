import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
import { assertVisualSystem } from './visual-system';

const evidence = resolve('..', 'dev/evidence/ui-1.2-e4');
const modules = ['hosts', 'keys', 'sftp', 'docker', 'system', 'minecraft', 'desktops', 'monitoring', 'zabbix', 'automations', 'settings', 'portable', 'tunnels', 'identities', 'known'];
const viewports = [{ width: 1440, height: 900 }, { width: 1100, height: 720 }];
async function settle(page: Page) {
    await expect(page.locator('.workspace-content h1:visible').first()).toBeVisible();
    for (const chart of await page.locator('.metric-chart-container').all()) await expect(chart).toHaveAttribute('aria-busy', 'false');
    await page.evaluate(() => document.fonts.ready);
    await page.locator('.toast:not(.error) button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click()));
}
async function shot(page: Page, name: string) { await page.screenshot({ path: resolve(evidence, `${name}.png`), animations: 'disabled' }); }
async function fits(page: Page) {
    expect(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)).toBe(false);
    expect(await page.locator('.workspace-content').evaluate(el => el.scrollWidth > el.clientWidth)).toBe(false);
    expect(await page.locator('.p-button').evaluateAll(elements => elements.filter(el => el.clientWidth && el.scrollWidth > el.clientWidth + 2).map(el => el.textContent))).toEqual([]);
}
for (const colorScheme of ['dark', 'light'] as const) for (const viewport of viewports) {
    const variant = `${colorScheme}-${viewport.width}x${viewport.height}`;
    test.describe(`delivery 4 ${variant}`, () => {
        test.use({ colorScheme, viewport });
        for (const module of modules) test(`${module} screen, sidebar and text geometry`, async ({ page }) => {
            const errors: string[] = [], failed: string[] = [];
            page.on('pageerror', e => errors.push(e.message));
            page.on('console', m => { if (m.type() === 'error' || (m.type() === 'warning' && m.text().includes('[Vue warn]'))) errors.push(m.text()); });
            page.on('requestfailed', r => failed.push(r.url()));
            page.on('response', r => { if (r.status() >= 400) failed.push(r.url()); });
            await page.goto(`/?scenario=workspace#/${module}`);
            await settle(page);
            for (const sidebar of ['open', 'collapsed']) {
                await fits(page);
                await assertVisualSystem(page, module);
                if (module === 'monitoring') {
                    await expect(page.locator('.monitor-list tbody tr')).toHaveCount(7);
                    expect(await page.locator('.monitor-state-count strong').allTextContents()).toEqual(['3', '1', '1', '1', '1']);
                    await expect(page.locator('.monitor-overview')).toContainText('Pausado');
                    await expect(page.locator('.monitor-overview')).toContainText('Reintentando');
                    await expect(page.locator('.status-bar button').filter({ hasText: '1 caído' })).toHaveText('3/7 arriba · 1 caído');
                    await expect(page.locator('.status-bar button span.danger-text')).toHaveText('· 1 caído');
                    await expect(page.locator('.monitor-name .state-up').first().locator('svg')).toBeVisible();
                    expect(await page.locator('.monitor-list td').evaluateAll(cells => cells.filter(cell => cell.scrollWidth > cell.clientWidth + 1).map(cell => cell.textContent))).toEqual([]);
                    expect(await page.locator('.monitor-latency').evaluateAll(cells => cells.filter(cell => {
                        const unit = cell.querySelector('span');
                        if (!unit) return false;
                        const value = [...cell.childNodes].find(node => node.nodeType === Node.TEXT_NODE && node.textContent?.trim());
                        if (!value) return true;
                        const range = document.createRange(); range.selectNodeContents(value);
                        return Math.abs(range.getBoundingClientRect().top - unit.getBoundingClientRect().top) > 1;
                    }).map(cell => cell.textContent))).toEqual([]);
                    const last = await page.locator('.monitor-list th').last().boundingBox(), frame = await page.locator('.monitor-list').boundingBox();
                    expect(last!.x + last!.width).toBeLessThanOrEqual(frame!.x + frame!.width);
                    if (viewport.width === 1440) {
                        const table = await page.locator('.monitor-list').boundingBox(), detail = await page.locator('.monitor-detail').boundingBox(), bottom = await page.locator('.status-bar').boundingBox();
                        expect(table!.y + table!.height).toBeLessThanOrEqual(bottom!.y);
                        expect(detail!.y + detail!.height).toBeLessThanOrEqual(bottom!.y);
                    }
                }
                if (module === 'hosts') {
                    await expect(page.locator('.host-detail .p-button-primary')).toHaveCount(1);
                    await expect(page.locator('.host-detail .p-button-primary')).toHaveAccessibleName('Terminal');
                    await expect(page.locator('.host-detail > .mono')).toHaveCount(0);
                    await expect(page.locator('.host-detail .detail-section').first()).toContainText('túnel');
                    const buttons = await page.locator('.host-detail .detail-actions button').evaluateAll(nodes => nodes.map(node => node.getBoundingClientRect().top));
                    expect(new Set(buttons).size).toBe(1);
                }
                if (module === 'docker') {
                    for (const row of await page.locator('.docker-container').all()) {
                        const running = (await row.locator('.docker-state').textContent())?.includes('En ejecución');
                        if (running) await expect(row.getByRole('button', { name: 'Iniciar', exact: true })).toHaveCount(0);
                        else await expect(row.getByRole('button', { name: 'Abrir shell', exact: true })).toHaveCount(0);
                        if (viewport.width === 1440) {
                            const data = await row.locator('.docker-container-main').boundingBox(), actions = await row.locator('.docker-container-actions').boundingBox();
                            expect(actions!.y).toBeLessThan(data!.y + data!.height);
                            expect(actions!.x).toBeGreaterThan(data!.x);
                            const buttons = await row.locator('.docker-container-actions button').evaluateAll(elements => elements.map(el => el.getBoundingClientRect().top));
                            expect(new Set(buttons).size).toBe(1);
                        }
                    }
                }
                if (module === 'sftp') {
                    await expect(page.locator('.view-header').getByRole('checkbox', { name: 'Mostrar archivos ocultos' })).toBeVisible();
                    const crumbs = page.locator('.breadcrumbs').first();
                    await expect(crumbs.locator('>span')).toHaveCount((await crumbs.getByRole('button').count()) - 2);
                    for (const pane of await page.locator('.sftp-pane').all()) {
                        const date = await pane.getByRole('columnheader', { name: 'Fecha', exact: true }).boundingBox(), box = await pane.boundingBox();
                        expect(date!.x + date!.width).toBeLessThanOrEqual(box!.x + box!.width);
                        expect(await pane.locator('.sftp-files').evaluate(el => el.scrollWidth > el.clientWidth)).toBe(false);
                    }
                }
                if (module === 'zabbix') await expect(page.locator('.severity-legend')).toHaveCount(0);
                if (['identities', 'known'].includes(module)) await expect(page.locator('.workspace-content .card.table-frame')).toHaveCount(0);
                if (module === 'keys') {
                    await expect(page.locator('.key-table.card')).toHaveCount(0);
                    const frame = await page.locator('.key-table .table-frame').boundingBox(), table = await page.locator('.key-table table').boundingBox();
                    expect(frame!.height - table!.height).toBeLessThanOrEqual(2);
                }
                await shot(page, `${module}-${variant}-${sidebar}`);
                if (sidebar === 'open') { await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click(); await settle(page); }
            }
            expect(errors).toEqual([]); expect(failed).toEqual([]);
        });
        for (const module of ['hosts', 'keys', 'monitoring', 'zabbix', 'tunnels', 'identities', 'known', 'docker', 'system', 'minecraft', 'desktops', 'mosaics']) test(`${module} fresh vault has a single useful empty state`, async ({ page }) => {
                const errors: string[] = [], failed: string[] = [];
                page.on('pageerror', error => errors.push(error.message));
                page.on('console', message => { if (message.type() === 'error' || (message.type() === 'warning' && message.text().includes('[Vue warn]'))) errors.push(message.text()); });
                page.on('requestfailed', request => failed.push(request.url()));
                page.on('response', response => { if (response.status() >= 400) failed.push(response.url()); });
                await page.goto(`/?scenario=empty#/${module === 'mosaics' ? 'desktops' : module}`); await settle(page);
                const expand = page.getByRole('button', { name: 'Expandir barra lateral', exact: true });
                if (await expand.isVisible()) await expand.click();
                if (module === 'mosaics') await page.locator('.context-sidebar').getByRole('button', { name: /^Mosaicos/ }).click();
                for (const sidebar of ['open', 'collapsed']) {
                    await fits(page);
                    const emptyState = page.getByTestId('view-empty-state');
                    await expect(emptyState).toHaveCount(1);
                    await expect(emptyState.locator(':scope > .view-empty-icon')).toBeVisible();
                    await expect(emptyState.getByRole('heading', { level: 2 })).toHaveCount(1);
                    expect(await page.locator('.workspace-content .p-button-primary').count()).toBeLessThanOrEqual(1);
                    await expect(page.locator('.view-header .p-button-primary')).toHaveCount(0);
                    if (module === 'tunnels') await expect(page.locator('.tunnel-filter')).toHaveCount(0);
                    if (module === 'system') await expect(page.locator('.system-tabs, .system-host-control')).toHaveCount(0);
                    if (module === 'docker') await expect(page.locator('.docker-host-control')).toHaveCount(0);
                    if (module === 'monitoring') {
                        await expect(page.locator('.monitor-layout, .monitor-overview, .monitor-legend, .monitor-list thead')).toHaveCount(0);
                        await expect(page.getByRole('button', { name: 'Nuevo monitor', exact: true })).toHaveCount(1);
                        const empty = await page.locator('.monitoring-view > .empty-state').boundingBox(), content = await page.locator('.monitoring-view').boundingBox();
                        expect(empty!.width).toBe(content!.width - 48);
                    }
                    if (module === 'hosts') {
                        await expect(page.locator('.host-detail, .list-hint')).toHaveCount(0);
                        await expect(page.locator('.hosts-layout .empty-state')).toHaveCount(1);
                    }
                    if (['known', 'identities', 'zabbix'].includes(module)) await expect(page.locator('.workspace-content thead')).toHaveCount(0);
                    if (['docker', 'system'].includes(module)) await expect(page.locator('.workspace-content').getByRole('button', { name: 'Ir a Hosts', exact: true })).toBeVisible();
                    await shot(page, `${module}-empty-${variant}-${sidebar}`);
                    const action = { hosts: 'Nuevo host', keys: 'Generar llave', monitoring: 'Nuevo monitor', zabbix: 'Nuevo servidor Zabbix', tunnels: 'Nuevo túnel', identities: 'Crear', known: 'Importar y exportar', docker: 'Ir a Hosts', system: 'Ir a Hosts', minecraft: 'Añadir servidor', desktops: 'Añadir escritorio', mosaics: 'Crear mosaico' }[module]!;
                    await emptyState.getByRole('button', { name: action, exact: true }).click();
                    if (['known', 'docker', 'system'].includes(module)) {
                        await expect(page.locator('.workspace-content h1:visible')).toHaveText(module === 'known' ? 'Importar y exportar' : 'Hosts');
                        await page.locator('.workspace-tab').filter({ hasText: module === 'known' ? 'Hosts conocidos' : module === 'docker' ? 'Docker' : 'Sistema' }).click();
                        await expect(emptyState).toBeVisible();
                    } else {
                        const dialog = page.getByRole('dialog');
                        await expect(dialog).toBeVisible();
                        const titles: Record<string, string> = { hosts: 'Nuevo host', keys: 'Generar llave', monitoring: 'Nuevo monitor', zabbix: 'Nuevo servidor Zabbix', tunnels: 'Nuevo túnel', identities: 'Identidades', minecraft: 'Añadir servidor', desktops: 'Añadir escritorio', mosaics: 'Crear mosaico' };
                        await expect(dialog).toHaveAccessibleName(titles[module]);
                        await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
                        await expect(dialog).toHaveCount(0);
                    }
                    if (['hosts', 'keys'].includes(module)) {
                        await emptyState.getByRole('button', { name: 'Importar', exact: true }).click();
                        if (module === 'hosts') {
                            await expect(page.locator('.workspace-content h1:visible')).toHaveText('Importar y exportar');
                            await page.locator('.workspace-tab').filter({ hasText: 'Hosts' }).first().click();
                        } else {
                            await expect(page.getByRole('dialog')).toHaveAccessibleName('Importar llave');
                            await page.getByRole('dialog').getByRole('button', { name: 'Cancelar', exact: true }).click();
                        }
                    }
                    if (sidebar === 'open') await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click();
                }
                expect(errors).toEqual([]); expect(failed).toEqual([]);
        });
        test('filters with no matches keep neutral text and monitor summary retains both facts', async ({ page }) => {
            await page.goto('/?scenario=workspace#/monitoring'); await settle(page);
            await page.evaluate(async () => {
                const source = '/src/stores/operations.ts'; const { useOperations } = await import(source);
                useOperations().monitorGroup = 'No matching group';
            });
            await expect(page.locator('.monitor-list .empty-inline')).toHaveText('No hay resultados para tu búsqueda.');
            await expect(page.getByTestId('view-empty-state')).toHaveCount(0);
            await expect(page.locator('.monitor-list')).not.toContainText('Añade un monitor');
            await page.evaluate(async () => {
                const source = '/src/stores/operations.ts'; const { useOperations } = await import(source);
                useOperations().monitors.forEach((monitor: { status: string }) => { monitor.status = 'up'; });
            });
            await expect(page.locator('.status-bar button').filter({ hasText: '7/7 arriba' })).toHaveText('7/7 arriba');
            await expect(page.locator('.status-bar button span.danger-text')).toHaveCount(0);
            await page.goto('/?scenario=workspace#/hosts'); await settle(page);
            await page.evaluate(async () => {
                const source = '/src/stores/workspace.ts'; const { useWorkspace } = await import(source);
                useWorkspace().search = 'No matching host';
            });
            await expect(page.locator('.hosts-list .empty-inline')).toHaveText('No hay resultados para tu búsqueda.');
            await expect(page.getByTestId('view-empty-state')).toHaveCount(0);
            await page.goto('/?scenario=workspace#/docker'); await settle(page);
            await page.getByRole('textbox', { name: 'Filtrar contenedores, imágenes o proyectos', exact: true }).fill('No matching container');
            await expect(page.locator('.docker-view .empty-inline')).toHaveText('No hay contenedores que coincidan con los filtros.');
            await expect(page.getByTestId('view-empty-state')).toHaveCount(0);
        });
        test('locked vault and first run have one focused entry screen', async ({ page }) => {
            for (const scenario of ['', 'locked']) {
                await page.goto(`/?scenario=${scenario}`);
                await expect(page.locator('.vault-screen')).toBeVisible();
                await expect(page.locator('.app-shell')).not.toBeVisible();
                await expect(page.getByRole('tab')).toHaveCount(0);
                await shot(page, `${scenario || 'first-run'}-${variant}`);
            }
        });
        test('creation and edit dialogs focus fields and name their actions', async ({ page }) => {
            for (const [module, action, submit] of [['hosts', 'Nuevo host', 'Crear'], ['keys', 'Generar llave', 'Generar'], ['tunnels', 'Nuevo túnel', 'Crear'], ['identities', 'Crear', 'Crear'], ['monitoring', 'Nuevo monitor', 'Crear'], ['zabbix', 'Nuevo servidor Zabbix', 'Crear'], ['minecraft', 'Añadir servidor', 'Crear'], ['desktops', 'Añadir escritorio', 'Crear']]) {
                await page.goto(`/?scenario=workspace#/${module}`); await settle(page);
                await page.getByRole('button', { name: action, exact: true }).click();
                const dialog = page.getByRole('dialog'), field = dialog.locator('input:not([type=hidden]):not(:disabled),select:not(:disabled),textarea:not(:disabled)').first();
                await expect(field).toBeFocused();
                await expect(dialog.getByRole('button', { name: submit, exact: true })).toBeVisible();
                await expect(dialog.getByText(/vacío para conservar|vacía para conservar/)).toHaveCount(0);
                await page.keyboard.press('Tab');
                expect(await dialog.evaluate(el => el.contains(document.activeElement))).toBe(true);
                await page.keyboard.press('Escape'); await expect(dialog).toHaveCount(0);
            }
            await page.goto('/?scenario=workspace#/hosts'); await settle(page);
            await page.locator('.host-detail').getByRole('button', { name: 'Editar', exact: true }).click();
            await expect(page.getByRole('dialog').getByRole('textbox', { name: 'Nombre', exact: true })).toBeFocused();
            await expect(page.getByRole('dialog').getByRole('button', { name: 'Guardar', exact: true })).toBeVisible();
        });
    });
}
test('empty vault stays error-free across background monitor ticks', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
    await page.clock.install();
    await page.goto('/?scenario=empty#/monitoring'); await settle(page);
    await page.clock.fastForward(25000);
    await expect(page.getByTestId('view-empty-state')).toBeVisible();
    await expect(page.locator('.status-bar button').filter({ hasText: '0/0 arriba' })).toHaveText('0/0 arriba');
    expect(errors).toEqual([]);
});

test('singular and plural text uses the actual Spanish translations', async ({ page }) => {
    await page.goto('/?scenario=workspace#/hosts'); await settle(page);
    const actual = await page.evaluate(async () => {
        const source = '/src/i18n.ts'; const { i18n } = await import(source);
        return ['terminal.sessions', 'terminal.panes', 'tunnels.count', 'sftp.activeCount', 'zabbix.problemCount', 'hosts.total'].map(key => [1, 2].map(count => i18n.global.t(key, { count })));
    });
    expect(actual).toEqual([['1 sesión', '2 sesiones'], ['1 panel', '2 paneles'], ['1 túnel', '2 túneles'], ['1 transferencia', '2 transferencias'], ['1 problema', '2 problemas'], ['1 host', '2 hosts']]);
});

test('inactive tabs leave the bottom border continuous beneath the strip', async ({ page }) => {
    await page.goto('/?scenario=workspace#/monitoring'); await settle(page);
    const bar = await page.locator('.workspace-tab-bar').boundingBox(), strip = await page.locator('.workspace-tabs').boundingBox();
    // Chrome may report fractions such as 47.996; a real 1px gap still fails.
    expect(Math.abs(strip!.y + strip!.height - (bar!.y + bar!.height - 1))).toBeLessThan(0.05);
    for (const tab of await page.locator('.workspace-tab:not(.selected)').all()) {
        const box = await tab.boundingBox();
        expect(box!.y + box!.height).toBeLessThan(bar!.y + bar!.height - 1 + 0.05);
    }
});
for (const viewport of [{ width: 768, height: 1024 }, { width: 390, height: 844 }]) {
    test(`narrow layout remains usable at ${viewport.width}`, async ({ page }) => {
        await page.setViewportSize(viewport);
        for (const module of ['hosts', 'keys', 'monitoring', 'docker', 'identities', 'known', 'desktops', 'sftp', 'zabbix']) {
            await page.goto(`/?scenario=workspace#/${module}`); await settle(page);
            // On a phone the contextual navigation is folded to expose the workspace.
            const collapse = page.getByRole('button', { name: 'Plegar barra lateral', exact: true });
            if (viewport.width === 390 && await collapse.isVisible()) await collapse.click();
            await fits(page);
            if (module === 'sftp') {
                const file = page.getByRole('region', { name: 'Panel derecho', exact: true }).getByRole('button', { name: 'config.json', exact: true });
                await file.dblclick();
                await expect(page.locator('.editor-view:visible .cm-content')).toBeVisible();
            }
            await shot(page, `${module}-narrow-${viewport.width}`);
        }
    });
}

for (const scenario of ['locked', 'fresh']) for (const keyring of [true, false]) test(`vault button keeps its distance: ${scenario}, ${keyring ? 'with' : 'without'} a keyring`, async ({ page }) => {
  await page.goto(`/?scenario=${scenario}${keyring ? '' : '&noKeyring=1'}#/hosts`);
  const button = page.locator('.vault-card form > [type="submit"]');
  await expect(button).toBeVisible();
  await expect(page.locator('.vault-card .remember')).toHaveCount(keyring ? 1 : 0);
  const gap = () => button.evaluate(el => el.getBoundingClientRect().top - el.previousElementSibling!.getBoundingClientRect().bottom);
  expect(await gap()).toBeCloseTo(24, 0);
  if (scenario === 'locked') await page.screenshot({ animations: 'disabled', path: resolve(`../dev/evidence/session/vault-${keyring ? 'keyring' : 'no-keyring'}.png`) });
});

test('debug setting is saved and the diagnostics can be copied and saved', async ({ page }) => {
  await page.goto('/?scenario=workspace#/settings'); await settle(page);
  await page.getByRole('button', { name: 'General', exact: true }).click();
  const debug = page.getByRole('checkbox', { name: 'Registrar más detalle en los logs', exact: true });
  await expect(debug).not.toBeChecked(); await debug.check();
  await page.screenshot({ animations: 'disabled', path: resolve('../dev/evidence/session/settings-debug.png') });
  await page.getByRole('button', { name: 'Guardar ajustes', exact: true }).click();
  await expect.poll(() => page.evaluate(() => JSON.parse(sessionStorage.getItem('kiitos-mock-settings') || '{}').debug_logging)).toBe(true);
  await page.getByRole('button', { name: 'Acerca de', exact: true }).click();
  await page.getByRole('button', { name: 'Copiar diagnóstico', exact: true }).click();
  await expect(page.locator('.toast').filter({ hasText: 'Copiado' })).toBeVisible();
  await page.getByRole('button', { name: 'Guardar diagnóstico…', exact: true }).click();
  await expect(page.locator('.toast').filter({ hasText: 'Diagnóstico guardado' })).toBeVisible();
  await page.screenshot({ animations: 'disabled', path: resolve('../dev/evidence/session/settings-about.png') });
});
