import { test, expect } from '@playwright/test';
import { resolve } from 'node:path';

const evidence = resolve('../dev/evidence/sidebar');
for (const theme of ['dark', 'light'] as const) test(`sidebar counts and settings entries line up ${theme}`, async ({ page }) => {
  await page.emulateMedia({ colorScheme: theme });
  await page.goto('/?scenario=workspace#/hosts');
  const sidebar = page.locator('.context-sidebar');
  const group = sidebar.locator('.group-line').first();
  await expect(group).toBeVisible();
  // Todos los hosts, every group and Favoritos: same right edge and height.
  const boxes = await sidebar.locator('.sidebar-item .count, .group-line .count').evaluateAll(els => els.map(el => {
    const { right, height } = el.getBoundingClientRect();
    return { right, height };
  }));
  expect(boxes.length).toBeGreaterThan(2);
  for (const box of boxes) {
    expect(Math.abs(box.right - boxes[0]!.right)).toBeLessThanOrEqual(0.5);
    expect(Math.abs(box.height - boxes[0]!.height)).toBeLessThanOrEqual(0.5);
  }
  await page.screenshot({ animations: 'disabled', path: resolve(evidence, `groups-${theme}.png`) });

  // The edit button takes the place of the count, also with the keyboard.
  const edit = group.locator('.edit-group'), count = group.locator('.count');
  await expect(count).toBeVisible();
  await group.hover();
  await expect(edit).toHaveCSS('opacity', '1');
  await expect(count).toBeHidden();
  await page.screenshot({ animations: 'disabled', path: resolve(evidence, `groups-hover-${theme}.png`) });
  await page.mouse.move(900, 400);
  await expect(count).toBeVisible();
  await edit.focus();
  await expect(edit).toHaveCSS('opacity', '1');
  await expect(count).toBeHidden();
  await edit.click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await page.goto('/?scenario=workspace#/settings');
  await expect(sidebar.getByRole('button', { name: 'Importar y exportar', exact: true })).toBeVisible();
  // The block at the bottom is common to every module and keeps its icons.
  await expect(page.locator('.context-sidebar > .sidebar-item svg')).toHaveCount(0);
  await page.screenshot({ animations: 'disabled', path: resolve(evidence, `settings-${theme}.png`) });
});

test('a dialog keeps the footer button in use when its opening ends', async ({ page }) => {
  await page.goto('/?scenario=workspace#/hosts');
  await page.addStyleTag({ content: '.p-dialog-enter-active { animation-duration: 1500ms !important; transition-duration: 1500ms !important; }' });
  await page.getByRole('button', { name: 'Nuevo host', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Nuevo host', exact: true });
  await dialog.getByRole('textbox', { name: 'Dirección', exact: true }).fill('example.test');
  const create = dialog.getByRole('button', { name: 'Crear', exact: true });
  await create.focus();
  await expect(dialog).toHaveClass(/p-dialog-enter-active/);
  await expect(dialog).not.toHaveClass(/p-dialog-enter/);
  await expect(create).toBeFocused();
});

test('a dialog keeps the field in use when its opening ends', async ({ page }) => {
  await page.goto('/?scenario=workspace#/hosts');
  // A long opening makes the moment easy to hit.
  await page.addStyleTag({ content: '.p-dialog-enter-active { animation-duration: 1500ms !important; transition-duration: 1500ms !important; }' });
  await page.getByRole('button', { name: 'Nuevo host', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Nuevo host', exact: true });
  await expect(dialog.getByRole('textbox', { name: 'Nombre', exact: true })).toBeFocused();
  const address = dialog.getByRole('textbox', { name: 'Dirección', exact: true });
  await address.focus();
  await expect(dialog).toHaveClass(/p-dialog-enter-active/);
  await expect(dialog).not.toHaveClass(/p-dialog-enter/);
  await expect(address).toBeFocused();
  await page.keyboard.type('example.test');
  await expect(address).toHaveValue('example.test');
});
