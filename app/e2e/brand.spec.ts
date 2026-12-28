import { test, expect, type Page, type Locator } from '@playwright/test';
import { resolve } from 'node:path';

type Theme = 'dark' | 'light';
const master = 'Ficticia-Kiitos-2026';
const evidence = resolve('..', 'dev', 'evidence', 'brand');
const viewports = [
    { width: 1440, height: 900 }, { width: 1100, height: 720 },
    { width: 768, height: 1024 }, { width: 390, height: 844 },
];

function runtime(page: Page) {
    const errors: string[] = [], failures: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
    page.on('requestfailed', request => failures.push(request.url()));
    page.on('response', response => { if (response.status() >= 400) failures.push(`${response.status()} ${response.url()}`); });
    return () => { expect(errors).toEqual([]); expect(failures).toEqual([]); };
}

async function horizontal(container: Locator, theme: Theme, alt: string) {
    const image = container.locator('img:visible');
    await expect(image).toHaveCount(1);
    await expect(image).toHaveAttribute('src', new RegExp(`kiitos-horizontal-${theme === 'dark' ? 'oscuro' : 'claro'}`));
    await expect(image).toHaveAttribute('alt', alt);
    await expect(image).toBeInViewport({ ratio: 1 });
    await expect(image).toHaveJSProperty('complete', true);
    expect(await image.evaluate((el: HTMLImageElement) => el.naturalWidth)).toBeGreaterThan(0);
    expect((await image.boundingBox())!.width).toBe(192);
}

async function shot(page: Page, name: string) {
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: resolve(evidence, `${name}.png`), animations: 'disabled' });
}

async function section(page: Page, value: 'about' | 'appearance') {
    const picker = page.getByRole('combobox', { name: 'Sección de ajustes', exact: true });
    if (await picker.isVisible()) await picker.selectOption(value);
    else await page.locator('.context-sidebar').getByRole('button', { name: value === 'about' ? 'Acerca de' : 'Apariencia', exact: true }).click();
}

async function appTheme(page: Page, theme: Theme) {
    // Seed the saved preference for first-run/locked screens, which have no theme picker.
    await page.evaluate(async theme => {
        const workspaceSource = '/src/stores/workspace.ts', tokensSource = '/src/theme/tokens.ts';
        const { useWorkspace } = await import(workspaceSource), { applyAppearance } = await import(tokensSource);
        const s = useWorkspace();
        s.settings.theme = theme;
        applyAppearance(theme, s.settings.density);
    }, theme);
}

for (const theme of ['light', 'dark'] as const) {
    for (const viewport of viewports) {
        const variant = `${theme}-${viewport.width}x${viewport.height}`;
        test.describe(`brand ${variant}`, () => {
            // The app preference intentionally disagrees with the system throughout.
            test.use({ viewport, colorScheme: theme === 'dark' ? 'light' : 'dark' });
            test('create, loading, onboarding, rail, About and unlock follow the app theme', async ({ page }) => {
                const clean = runtime(page);
                await page.goto('/');
                await expect(page.getByRole('heading', { name: 'Crea tu bóveda', exact: true })).toBeVisible();
                await appTheme(page, theme);
                const vaultBrand = page.locator('.vault-card .brand');
                await horizontal(vaultBrand, theme, 'Kiitos');
                await shot(page, `vault-create-${variant}`);

                // Check computed visibility synchronously in the class-changing task: no observer/next paint lag.
                expect(await vaultBrand.evaluate(container => {
                    const root = document.documentElement, original = root.classList.contains('dark');
                    const result = [false, true].map(dark => {
                        root.classList.toggle('dark', dark);
                        const visible = [...container.querySelectorAll('img')].filter(img => getComputedStyle(img).display !== 'none');
                        return visible.length === 1 && visible[0]!.getAttribute('src')!.includes(dark ? 'oscuro' : 'claro');
                    });
                    root.classList.toggle('dark', original);
                    return result;
                })).toEqual([true, true]);

                // Hold the real loading branch deterministically, without a timing-dependent screenshot.
                await page.evaluate(async () => {
                    const source = '/src/stores/workspace.ts';
                    (await import(source)).useWorkspace().ready = false;
                });
                const loading = page.getByRole('status').filter({ has: page.locator('.brand-logo--symbol') });
                await expect(loading.locator('img')).toHaveAttribute('src', /kiitos-isotipo\.svg/);
                await expect(loading.locator('img')).toHaveAttribute('alt', '');
                await expect(loading.locator('img')).toHaveJSProperty('complete', true);
                expect((await loading.locator('img').boundingBox())!.width).toBeCloseTo(56, 1);
                await shot(page, `loading-${variant}`);
                await page.evaluate(async () => {
                    const source = '/src/stores/workspace.ts';
                    (await import(source)).useWorkspace().ready = true;
                });

                await page.getByLabel('Contraseña maestra', { exact: true }).fill(master);
                await page.getByLabel('Repite la contraseña', { exact: true }).fill(master);
                await page.getByRole('button', { name: 'Crea tu bóveda', exact: true }).click();
                await expect(page.getByRole('heading', { name: 'Trae tus conexiones', exact: true })).toBeVisible();
                await horizontal(vaultBrand, theme, 'Kiitos');
                await shot(page, `onboarding-import-${variant}`);
                await page.getByRole('button', { name: 'Continuar', exact: true }).click();
                await page.getByRole('button', { name: theme === 'dark' ? 'Oscuro' : 'Claro', exact: true }).click();
                await horizontal(vaultBrand, theme, 'Kiitos');
                await shot(page, `onboarding-appearance-${variant}`);
                await page.getByRole('button', { name: 'Empezar', exact: true }).click();

                const rail = page.locator('.module-rail'), symbol = rail.locator('.rail-brand img');
                await expect(rail).toBeVisible();
                await expect(symbol).toHaveAttribute('src', /kiitos-isotipo-pequeno\.svg/);
                await expect(symbol).toHaveAttribute('alt', '');
                expect((await symbol.boundingBox())!.width).toBeCloseTo(28, 1);
                await expect(rail.locator(':scope > button')).toHaveCount(11);
                expect(await rail.evaluate(el => el.scrollHeight <= el.clientHeight)).toBe(true);
                const box = (await rail.boundingBox())!, mark = (await symbol.boundingBox())!;
                expect(Math.abs(mark.x + mark.width / 2 - box.x - box.width / 2)).toBeLessThanOrEqual(1);
                await shot(page, `rail-${variant}`);

                await rail.getByRole('button', { name: 'Ajustes', exact: true }).click();
                if (viewport.width === 390) {
                    await page.getByRole('button', { name: 'Plegar barra lateral', exact: true }).click();
                    await expect(page.getByRole('combobox', { name: 'Sección de ajustes', exact: true })).toBeVisible();
                }
                await section(page, 'about');
                const about = page.locator('.about-brand');
                await horizontal(about, theme, '');
                await expect(about.getByRole('heading', { name: 'Kiitos', exact: true, level: 2 })).toHaveClass('sr-only');
                await shot(page, `about-${variant}`);
                // Settings preview updates the logo before saving, then restore the saved theme.
                await section(page, 'appearance');
                await page.getByLabel('Tema', { exact: true }).selectOption(theme === 'dark' ? 'light' : 'dark');
                await section(page, 'about');
                await horizontal(about, theme === 'dark' ? 'light' : 'dark', '');
                await section(page, 'appearance');
                await page.getByLabel('Tema', { exact: true }).selectOption(theme);
                await page.getByRole('button', { name: 'Guardar ajustes', exact: true }).click();
                await page.getByRole('button', { name: 'Bloquear bóveda', exact: true }).click();
                await expect(page.getByRole('heading', { name: 'Desbloquea tu bóveda', exact: true })).toBeVisible();
                await horizontal(vaultBrand, theme, 'Kiitos');
                await shot(page, `vault-unlock-${variant}`);
                await expect(page.locator('.brand-mark')).toHaveCount(0);
                expect(await page.locator('.rail-brand, .brand, .loading-screen, .about-brand').getByText('K', { exact: true }).count()).toBe(0);
                clean();
            });
        });
    }
}

test('brand shipped SVGs load under the Tauri image CSP and switch with the app preference', async ({ page }) => {
    const clean = runtime(page);
    await page.emulateMedia({ colorScheme: 'light' });
    await page.route('**/*', async route => {
        if (route.request().resourceType() !== 'document') return route.continue();
        const response = await route.fetch();
        await route.fulfill({ response, headers: { ...response.headers(), 'content-security-policy': "img-src 'self' data: asset:" } });
    });
    await page.goto('/');
    await horizontal(page.locator('.brand'), 'light', 'Kiitos');
    await page.getByLabel('Contraseña maestra', { exact: true }).fill(master);
    await page.getByLabel('Repite la contraseña', { exact: true }).fill(master);
    await page.getByRole('button', { name: 'Crea tu bóveda', exact: true }).click();
    await page.getByRole('button', { name: 'Continuar', exact: true }).click();
    await page.getByRole('button', { name: 'Oscuro', exact: true }).click();
    await horizontal(page.locator('.brand'), 'dark', 'Kiitos');
    await page.getByRole('button', { name: 'Empezar', exact: true }).click();
    await page.locator('.module-rail').getByRole('button', { name: 'Ajustes', exact: true }).click();
    await page.locator('.context-sidebar').getByRole('button', { name: 'Acerca de', exact: true }).click();
    await horizontal(page.locator('.about-brand'), 'dark', '');
    expect(await page.locator('.about-brand img').evaluateAll(images => images.every(image => {
        const img = image as HTMLImageElement;
        return img.complete && img.naturalWidth > 0 && new URL(img.src).origin === location.origin;
    }))).toBe(true);
    await page.getByRole('button', { name: 'Bloquear bóveda', exact: true }).click();
    await horizontal(page.locator('.brand'), 'dark', 'Kiitos');
    clean();
});
