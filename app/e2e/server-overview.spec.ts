import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
import { visualViolations } from './visual-system';
const calls = (page: Page) => page.evaluate(() => (window as unknown as { __kiitosMockCalls: { command: string; args: Record<string, unknown> }[] }).__kiitosMockCalls);
const statsCalls = async (page: Page) => (await calls(page)).filter(c => c.command === 'system_stats' && c.args.onlyConnected === false);
async function start(page: Page, mode = '', language = 'es') {
  await page.goto(`/?scenario=workspace&stats=${mode}&language=${language}#/system`);
  await expect(page.getByRole('tab', { name: language === 'es' ? 'Resumen' : 'Overview', exact: true })).toHaveAttribute('aria-selected', 'true');
}
async function visible(page: Page, value: boolean) {
  await page.evaluate(value => { Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => value ? 'visible' : 'hidden' }); document.dispatchEvent(new Event('visibilitychange')); }, value);
}
test('default overview connects, lazy services, first reading, per-core semantics and settings persistence', async ({ page }) => {
  await start(page); await expect(page.locator('.stats-machine')).toContainText('Debian GNU/Linux');
  expect((await calls(page)).filter(c => c.command === 'system_units')).toHaveLength(0);
  await expect(page.locator('.stats-no-history')).toHaveCount(3);
  await page.getByRole('button', { name: 'Pausar', exact: true }).click();
  await page.getByRole('button', { name: 'Actualizar resumen', exact: true }).click();
  await expect(page.locator('.metric-chart canvas')).toHaveCount(3);
  await expect(page.locator('.stats-processes')).toContainText('124,5 %');
  await page.getByRole('combobox', { name: 'Ordenar procesos por', exact: true }).selectOption('memory'); await expect(page.locator('.stats-processes tbody')).toContainText('postgres');
  await page.getByRole('combobox', { name: 'Intervalo', exact: true }).selectOption('30');
  await expect.poll(async () => (await calls(page)).filter(c => c.command === 'settings_save').at(-1)?.args.value).toMatchObject({ stats_interval_secs: 30 });
  await page.getByRole('tab', { name: 'Resumen', exact: true }).focus(); await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('tab', { name: 'Servicios', exact: true })).toBeFocused(); await expect(page.getByTestId('unit-backup.service')).toBeVisible();
  await page.keyboard.press('End'); await expect(page.getByRole('tab', { name: 'Logs', exact: true })).toBeFocused();
  await page.keyboard.press('Home'); await expect(page.getByRole('tab', { name: 'Resumen', exact: true })).toBeFocused();
  await page.reload(); await expect(page.getByRole('combobox', { name: 'Intervalo', exact: true })).toHaveValue('30');
});

test('polling stops for inner tabs, other modules and workspace tabs, hidden window, pause and lock', async ({ page }) => {
  await start(page); await expect(page.locator('.stats-machine')).toBeVisible();
  await page.clock.install();
  for (const action of ['inner', 'module', 'workspace', 'window', 'pause'] as const) {
    if (action === 'inner') await page.getByRole('tab', { name: 'Servicios', exact: true }).click();
    if (action === 'module') await page.getByRole('button', { name: 'Hosts', exact: true }).first().click();
    if (action === 'workspace') await page.getByRole('tab', { name: 'Hosts', exact: true }).click();
    if (action === 'window') await visible(page, false);
    if (action === 'pause') await page.getByRole('button', { name: 'Pausar', exact: true }).click();
    const count = (await statsCalls(page)).length; await page.clock.runFor(20000); expect((await statsCalls(page)).length, action).toBe(count);
    if (action === 'inner') await page.getByRole('tab', { name: 'Resumen', exact: true }).click();
    if (action === 'module' || action === 'workspace') await page.getByRole('tab', { name: 'Sistema', exact: true }).click();
    if (action === 'window') await visible(page, true);
    if (action === 'pause') await page.getByRole('button', { name: 'Reanudar', exact: true }).click();
    await expect.poll(async () => (await statsCalls(page)).length).toBe(count + 1);
  }
  await page.getByRole('button', { name: 'Bloquear bóveda', exact: true }).click(); const count = (await statsCalls(page)).length; await page.clock.runFor(20000); expect((await statsCalls(page)).length).toBe(count);
  await expect(page.locator('.server-overview')).toHaveCount(0);
});

test('a slow host does not hold up another one and its answer is discarded', async ({ page }) => {
  await start(page, 'slow'); await expect.poll(async () => (await statsCalls(page)).length).toBe(1);
  await page.getByRole('button', { name: 'api-01', exact: true }).click();
  await expect(page.locator('.stats-machine')).toContainText('api-01'); await expect(page.locator('.stats-machine')).not.toContainText('web-01');
  expect((await statsCalls(page)).map(c => c.args.hostId)).toEqual(['web-01', 'api-01']);
  await page.getByRole('button', { name: 'Pausar', exact: true }).click();
});

test('error retains dated data and history, stops until retry, then recovers', async ({ page }) => {
  await start(page, 'error'); await expect(page.locator('.stats-machine')).toBeVisible();
  const updated = await page.locator('.stats-updated').textContent();
  await page.getByRole('button', { name: 'Actualizar resumen', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('read.sh: permission denied'); await expect(page.locator('.stats-data')).toHaveClass(/stats-stale/);
  await expect(page.locator('.stats-updated')).toContainText(updated!);
  await page.clock.install(); await page.clock.runFor(60000); expect(await statsCalls(page)).toHaveLength(2);
  await page.getByRole('button', { name: 'Reintentar', exact: true }).click(); await expect(page.getByRole('alert')).toHaveCount(0); await expect(page.locator('.metric-chart canvas')).toHaveCount(3);
});

test('unsupported identifies the OS and links to logs; failures include details; missing values stay unavailable', async ({ page }) => {
  await start(page, 'unsupported'); await expect(page.getByRole('heading', { name: 'Resumen no disponible en FreeBSD', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Logs', exact: true }).click(); await expect(page.getByRole('tab', { name: 'Logs', exact: true })).toHaveAttribute('aria-selected', 'true');
  await start(page, 'failed'); await expect(page.getByRole('alert')).toContainText('read.sh: permission denied');
  await start(page, 'missing'); await expect(page.locator('.stats-machine')).toContainText('No disponible');
  await expect(page.locator('.server-overview')).not.toContainText(/NaN|undefined|(?<!\d)0 %/); await expect(page.locator('.stats-processes')).toContainText('No disponible'); await expect(page.locator('.stats-machine')).not.toContainText('Reinicio pendiente');
});

test('host preview never connects, full summary connects to that host and connected preview refreshes only on request', async ({ page }) => {
  await page.goto('/?scenario=workspace');
  await page.locator('.host-name').filter({ hasText: 'web-01' }).dblclick();
  await expect(page.locator('.host-server-stats')).toContainText('Conecta al host para ver su estado');
  const preview = (await calls(page)).filter(c => c.command === 'system_stats');
  expect(preview.length).toBeGreaterThan(0); expect(preview.every(c => c.args.hostId === 'web-01' && c.args.onlyConnected === true)).toBe(true);
  expect((await calls(page)).filter(c => ['terminal_open_ssh', 'host_test_connection'].includes(c.command))).toHaveLength(0);
  await page.getByRole('button', { name: 'Ver resumen completo', exact: true }).click(); await expect(page.locator('.stats-machine')).toContainText('web-01');
  await page.getByRole('tab', { name: 'web-01', exact: true }).click(); await expect(page.locator('.host-server-stats')).toContainText('Disco más lleno');
  const count = (await calls(page)).filter(c => c.command === 'system_stats').length;
  await page.clock.install(); await page.clock.runFor(20000); expect((await calls(page)).filter(c => c.command === 'system_stats')).toHaveLength(count);
  await page.locator('.host-server-stats').getByRole('button', { name: 'Actualizar resumen', exact: true }).click();
  await expect.poll(async () => (await calls(page)).filter(c => c.command === 'system_stats').length).toBe(count + 1);
});

for (const language of ['es', 'en']) for (const theme of ['dark', 'light'] as const) for (const [width, height] of [[1440, 900], [1100, 720], [390, 844]]) {
  test(`overview ${language} ${theme} ${width}: 128 cores, 36 disks, 64 interfaces, charts and keyboard fit`, async ({ page }) => {
    const errors: string[] = [], failures: string[] = [];
    page.on('pageerror', e => errors.push(e.message)); page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
    page.on('requestfailed', r => { if (r.failure()?.errorText !== 'net::ERR_ABORTED') failures.push(r.url()); }); page.on('response', r => { if (r.status() >= 400) failures.push(`${r.status()} ${r.url()}`); });
    await page.setViewportSize({ width: width!, height: height! }); await page.emulateMedia({ colorScheme: theme }); await start(page, 'large', language);
    await expect(page.locator('.stats-core')).toHaveCount(128); await expect(page.locator('.stats-disk')).toHaveCount(36); await expect(page.locator('.stats-interface')).toHaveCount(64);
    await page.getByRole('button', { name: language === 'es' ? 'Pausar' : 'Pause', exact: true }).click(); await page.getByRole('button', { name: language === 'es' ? 'Actualizar resumen' : 'Refresh overview', exact: true }).click(); await expect(page.locator('.metric-chart canvas')).toHaveCount(3);
    await page.evaluate(() => document.fonts.ready);
    expect(await page.locator('.system-view').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    for (const selector of ['.stats-cores', '.stats-disks', '.stats-interfaces']) {
      const list = page.locator(selector); expect(await list.evaluate(el => el.scrollHeight > el.clientHeight)).toBe(true);
      await list.focus(); await page.keyboard.press('End'); await expect.poll(() => list.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
    }
    const issues = await visualViolations(page); expect(issues).toEqual({ stateErrors: [], contrastErrors: [], targetErrors: [], typeErrors: [], buttonErrors: [] });
    await page.locator('.system-view').evaluate(el => el.scrollTop = 0);
    await page.screenshot({ path: resolve(`../dev/evidence/panel/${language}-${theme}-${width}-top.png`), animations: 'disabled' });
    await page.locator('.stats-processes').scrollIntoViewIfNeeded(); await expect(page.locator('.stats-processes tbody tr')).toHaveCount(10);
    if (width === 390) { const table = page.locator('.stats-processes .table-frame'); await table.focus(); await page.keyboard.press('ArrowRight'); await expect.poll(() => table.evaluate(el => el.scrollLeft)).toBeGreaterThan(0); }
    await page.screenshot({ path: resolve(`../dev/evidence/panel/${language}-${theme}-${width}-processes.png`), animations: 'disabled' });
    expect(errors).toEqual([]); expect(failures).toEqual([]);
  });
}

for (const language of ['es', 'en']) for (const theme of ['light', 'dark'] as const) test(`interval lines up with the buttons beside it: ${language} ${theme}`, async ({ page }) => {
  await page.emulateMedia({ colorScheme: theme });
  await page.setViewportSize({ width: 1440, height: 900 });
  await start(page, '', language); await expect(page.locator('.stats-machine')).toBeVisible();
  const boxes = await page.locator('.stats-controls .actions').evaluate(el => [...el.querySelectorAll('select, button')].map(item => { const { top, height } = item.getBoundingClientRect(); return { top, height }; }));
  expect(boxes).toHaveLength(3);
  for (const box of boxes) { expect(box.top).toBeCloseTo(boxes[0]!.top, 0); expect(box.height).toBeCloseTo(boxes[0]!.height, 0); }
  await page.screenshot({ animations: 'disabled', path: resolve(`../dev/evidence/session/overview-interval-${language}-${theme}.png`) });
});
