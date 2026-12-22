import { test, expect } from '@playwright/test';
import { resolve } from 'node:path';

for (const panel of ['Panel izquierdo', 'Panel derecho']) {
    test(`SFTP rejects relative paths and preserves POSIX backslashes in ${panel}`, async ({ page }) => {
        await page.goto('/?scenario=workspace#/sftp');
        const pane = page.getByRole('region', { name: panel });
        const path = pane.getByRole('textbox', { name: 'Ruta', exact: true });
        const home = panel === 'Panel izquierdo' ? '/home/operador/proyecto' : '/var/www/app';
        await expect(path).toHaveValue(home);
        await path.fill('assets'); await path.press('Enter');
        await expect(page.getByRole('alert')).toContainText('Escribe una ruta absoluta');
        await expect(path).toHaveValue(home);
        const folder = String.raw`dir\name`;
        await pane.getByRole('button', { name: 'Nueva carpeta', exact: true }).click();
        const dialog = page.getByRole('dialog');
        await dialog.getByLabel('Nombre', { exact: true }).fill(folder);
        await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
        await expect(dialog).toHaveCount(0);
        await pane.getByRole('checkbox', { name: `Seleccionar ${folder}`, exact: true }).check();
        await pane.getByRole('button', { name: 'Renombrar', exact: true }).click();
        const renamed = String.raw`new\name`;
        await dialog.getByLabel('Nombre', { exact: true }).fill(renamed);
        await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
        await expect(dialog).toHaveCount(0);
        await pane.getByRole('button', { name: renamed, exact: true }).click();
        await expect(path).toHaveValue(home + '/' + renamed);
        const crumbs = pane.getByRole('navigation', { name: 'Carpetas de la ruta' });
        await expect(crumbs.getByRole('button', { name: '/', exact: true })).toBeVisible();
        await pane.getByRole('button', { name: 'Subir un nivel', exact: true }).click();
        await expect(path).toHaveValue(home);
        await crumbs.getByRole('button', { name: '/', exact: true }).click();
        await expect(path).toHaveValue('/');
        await expect(pane.getByRole('button', { name: 'Subir un nivel', exact: true })).toBeDisabled();
        await page.screenshot({ path: resolve('..', 'dev', 'evidence', `polish-sftp-${panel === 'Panel izquierdo' ? 'local' : 'remote'}.png`) });
    });
}

test('snippet previews remain invalid after edits and ignore responses from prior selections', async ({ page }) => {
    await page.goto('/?scenario=workspace#/hosts');
    await page.getByRole('button', { name: 'Terminal local', exact: true }).click();
    await expect(page.locator('.terminal-state')).toHaveCount(0);
    await page.evaluate(async () => {
        const source = '/src/api/index.ts';
        const { snippets } = await import(source);
        const renders: { resolve: (result: string) => void }[] = [];
        Object.assign(window, { __polishRenders: renders });
        snippets.render = () => new Promise<string>(resolve => renders.push({ resolve }));
    });
    await page.getByRole('button', { name: 'Snippets', exact: true }).click();
    const dialog = page.getByRole('dialog');
    const insert = dialog.getByRole('button', { name: 'Insertar en terminal', exact: true });
    const resolveRender = async (index: number, result: string) => page.evaluate(({ index, result }) => {
        (window as unknown as { __polishRenders: { resolve: (value: string) => void }[] }).__polishRenders[index].resolve(result);
    }, { index, result });
    await dialog.getByRole('button', { name: 'Estado de servicio', exact: true }).click();
    await dialog.getByRole('textbox', { name: 'servicio', exact: true }).fill('postgres');
    await resolveRender(0, 'systemctl status nginx');
    await expect(insert).toBeDisabled();
    await expect(dialog.locator('pre')).toHaveCount(0);
    await dialog.getByRole('button', { name: 'Resolver variables', exact: true }).click();
    await dialog.getByRole('button', { name: 'Uso de disco', exact: true }).click();
    await resolveRender(1, 'systemctl status postgres');
    await expect(insert).toBeDisabled();
    await expect(dialog.locator('pre')).toHaveCount(0);
    await resolveRender(2, 'df -h');
    await expect(dialog.locator('pre')).toHaveText('df -h');
    await expect(insert).toBeEnabled();
    await page.screenshot({ path: resolve('..', 'dev', 'evidence', 'polish-snippet-generation.png') });
    await insert.click();
    await expect(page.locator('.xterm-rows')).toContainText('df -h');
});

for (const module of ['monitoring', 'zabbix']) {
    test(`${module} defers the chart engine and shows a loading state`, async ({ page }) => {
        let release!: () => void;
        const gate = new Promise<void>(resolve => { release = resolve; });
        const errors: string[] = [], failed: string[] = [];
        let requested = false;
        page.on('pageerror', e => errors.push(e.message));
        page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
        page.on('requestfailed', r => failed.push(r.url()));
        page.on('response', r => { if (r.status() >= 400) failed.push(r.url()); });
        await page.route(/\/(?:src\/utils\/metricChart\.ts|assets\/metricChart-[^/]+\.js)(?:\?.*)?$/, async route => { requested = true; await gate; await route.continue(); });
        try {
            await page.goto('/?scenario=workspace#/hosts');
            await expect(page.locator('.hosts-layout')).toBeVisible();
            expect(requested).toBe(false);
            await page.getByRole('button', { name: module === 'monitoring' ? 'Monitoreo' : 'Zabbix', exact: true }).first().click();
            const chart = page.locator('.metric-chart-container').first();
            await expect(chart).toHaveAttribute('aria-busy', 'true');
            await expect(chart.getByRole('status')).toContainText('Cargando');
            expect(requested).toBe(true);
            release();
            await expect(chart.locator('canvas')).toBeVisible();
            await expect(chart).toHaveAttribute('aria-busy', 'false');
            await expect(chart.getByRole('status')).toHaveCount(0);
            expect(errors).toEqual([]); expect(failed).toEqual([]);
        } finally { release(); }
    });
}
