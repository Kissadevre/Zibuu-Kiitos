import { test, expect } from '@playwright/test';
import { resolve } from 'node:path';

for (const width of [1440, 768, 390]) {
  test(`Windows local SFTP paths: breadcrumbs, Up and child navigation at ${width}px`, async ({ page }) => {
    const errors: string[] = [], failed: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
    page.on('requestfailed', request => failed.push(request.url()));
    page.on('response', response => { if (response.status() >= 400) failed.push(response.url()); });
    await page.setViewportSize({ width, height: width === 1440 ? 900 : width === 768 ? 1024 : 844 });
    await page.goto('/?scenario=workspace&localPaths=windows#/sftp');
    const left = page.getByRole('region', { name: 'Panel izquierdo' });
    const path = left.getByRole('textbox', { name: 'Ruta', exact: true });
    const crumbs = left.getByRole('navigation', { name: 'Carpetas de la ruta' });
    const up = left.getByRole('button', { name: 'Subir un nivel', exact: true });
    await expect(path).toHaveValue(String.raw`C:\Users\operador\proyecto`);
    if (width === 390) await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click();
    await expect(crumbs.getByRole('button', { name: 'C:\\', exact: true })).toBeVisible();
    await up.click();
    await expect(path).toHaveValue(String.raw`C:\Users\operador`);
    await crumbs.getByRole('button', { name: 'Users', exact: true }).click();
    await expect(path).toHaveValue(String.raw`C:\Users`);
    await up.click();
    await expect(path).toHaveValue('C:\\');
    await expect(up).toBeDisabled();
    await left.getByRole('button', { name: 'assets', exact: true }).click();
    await expect(path).toHaveValue('C:\\assets');
    await crumbs.getByRole('button', { name: 'C:\\', exact: true }).click();
    await expect(path).toHaveValue('C:\\');
    await left.getByRole('button', { name: 'Volver', exact: true }).click();
    await expect(path).toHaveValue('C:\\assets');
    await left.getByRole('button', { name: 'Adelante', exact: true }).click();
    await expect(path).toHaveValue('C:\\');
    await page.locator('.toast button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click()));
    await page.screenshot({ path: resolve('..', 'dev', 'evidence', `sftp-windows-${width}.png`) });
    expect(errors).toEqual([]);
    expect(failed).toEqual([]);
    expect(await page.locator('.tab-panel:visible').evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true);
  });
}

for (const style of ['windows', 'unc']) {
  test(`SFTP ${style}: native mkdir/rename, bookmarks and root prefix`, async ({ page }) => {
    await page.goto(`/?scenario=workspace&localPaths=${style}#/sftp`);
    const left = page.getByRole('region', { name: 'Panel izquierdo' });
    const path = left.getByRole('textbox', { name: 'Ruta', exact: true });
    const home = style === 'windows' ? String.raw`C:\Users\operador\proyecto` : String.raw`\\files.example.com\share\proyecto`;
    const root = style === 'windows' ? 'C:\\' : String.raw`\\files.example.com\share`;
    await expect(path).toHaveValue(home);
    await left.getByRole('button', { name: 'Nueva carpeta', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Nombre', { exact: true }).fill('Nueva carpeta');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await left.getByRole('checkbox', { name: 'Seleccionar Nueva carpeta', exact: true }).check();
    await left.getByRole('button', { name: 'Renombrar', exact: true }).click();
    await dialog.getByLabel('Nombre', { exact: true }).fill('Entregas');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await left.getByRole('button', { name: 'Entregas', exact: true }).click();
    await expect(path).toHaveValue(home + '\\Entregas');
    await left.getByRole('button', { name: 'Subir un nivel', exact: true }).click();
    await expect(path).toHaveValue(home);
    await left.getByRole('button', { name: 'Proyecto', exact: true }).click();
    await expect(path).toHaveValue(home);
    const crumbs = left.getByRole('navigation', { name: 'Carpetas de la ruta' });
    await crumbs.getByRole('button', { name: root, exact: true }).click();
    await expect(path).toHaveValue(root);
    await expect(left.getByRole('button', { name: 'Subir un nivel', exact: true })).toBeDisabled();
    await page.locator('.toast button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click()));
    await page.screenshot({ path: resolve('..', 'dev', 'evidence', `sftp-${style}-root.png`) });
    const right = page.getByRole('region', { name: 'Panel derecho' });
    await expect(right.getByRole('textbox', { name: 'Ruta', exact: true })).toHaveValue('/var/www/app');
    await right.getByRole('button', { name: 'Subir un nivel', exact: true }).click();
    await expect(right.getByRole('textbox', { name: 'Ruta', exact: true })).toHaveValue('/var/www');
  });
}
