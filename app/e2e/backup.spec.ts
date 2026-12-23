import { test, expect, type Page } from "@playwright/test";
import { resolve } from "node:path";
// Fictitious fixtures, split so secret scanners do not mistake them for real ones.
const password = ["Ficticia", "Respaldo", "2026"].join("-"), master = ["Ficticia", "Kiitos", "2026"].join("-");
async function settings(page: Page) {
  await page.goto("/?scenario=workspace#/settings");
  await page.getByRole("button", { name: "Respaldo", exact: true }).click();
}
async function preview(page: Page, fresh = false) {
  await page.getByRole("button", { name: fresh ? "Restaurar desde un respaldo" : "Restaurar respaldo", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Contraseña del respaldo", { exact: true }).fill(password);
  await dialog.getByRole("button", { name: "Ver vista previa", exact: true }).click();
  await expect(dialog).toHaveAccessibleName("Vista previa del respaldo");
  await expect(dialog).toContainText("22 de diciembre de 2026");
  await expect(dialog).toContainText("1.1.0-beta.1");
  return dialog;
}
test.beforeEach(async ({ page }) => { await page.emulateMedia({ colorScheme: "dark" }); });
test("create backup validates confirmation, warns about secrets and shows saved path", async ({ page }) => {
  await settings(page); await page.getByRole("button", { name: "Crear respaldo", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("El archivo contiene todos tus secretos");
  await expect(dialog).toContainText("no podrás recuperarlo");
  await dialog.getByLabel("Contraseña del respaldo", { exact: true }).fill(password);
  await expect(dialog.getByRole("meter")).toHaveAttribute("aria-valuenow", "3");
  await dialog.getByLabel("Repite la contraseña del respaldo", { exact: true }).fill("Distinta-Ficticia-2026");
  await dialog.getByRole("button", { name: "Crear respaldo", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Las contraseñas no coinciden");
  await dialog.getByLabel("Repite la contraseña del respaldo", { exact: true }).fill(password);
  await dialog.getByRole("button", { name: "Crear respaldo", exact: true }).click();
  await expect(page.getByRole("status").filter({ hasText: "Respaldo guardado" })).toContainText("/home/operador/Respaldos/kiitos-ficticio.kiitosbak");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});
test("restore-merge previews friendly counts and duplicates, shows report and refreshed hosts", async ({ page }) => {
  await settings(page); const dialog = await preview(page);
  await expect(dialog.getByRole("row", { name: "Llaves 2 1", exact: true })).toBeVisible();
  await expect(dialog).toContainText("Al combinar se agregarán como hosts separados");
  await dialog.getByRole("button", { name: "Combinar", exact: true }).click();
  await expect(dialog).toHaveAccessibleName("Respaldo combinado");
  await expect(dialog).toContainText("Elementos omitidos por referencias no disponibles: 1");
  await dialog.getByRole("button", { name: "Cerrar", exact: true }).last().click();
  await page.getByRole("tab", { name: "Hosts", exact: true }).click();
  await expect(page.locator(".host-table tbody tr")).toHaveCount(7);
});
test("restore-replace requires current master and blocks closing until mock restart to locked screen", async ({ page }) => {
  await settings(page); const dialog = await preview(page);
  await dialog.getByRole("radio", { name: /^Reemplazar/ }).check();
  await expect(dialog).toContainText("antes se guarda una copia en la carpeta de datos");
  await expect(dialog).not.toContainText("Al combinar se agregarán");
  await dialog.getByRole("button", { name: "Continuar", exact: true }).click();
  await dialog.getByLabel("Contraseña maestra actual", { exact: true }).fill("Incorrecta-Ficticia");
  await dialog.getByRole("button", { name: "Reemplazar bóveda", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("La contraseña no es correcta");
  await dialog.getByLabel("Contraseña maestra actual", { exact: true }).fill(master);
  await dialog.getByRole("button", { name: "Reemplazar bóveda", exact: true }).click();
  await expect(dialog).toHaveAccessibleName("Restaurando… Kiitos se reiniciará");
  await expect(dialog.getByRole("button")).toHaveCount(0);
  await page.keyboard.press("Escape"); await expect(dialog).toBeVisible();
  await expect(page.getByRole("heading", { name: "Desbloquea tu bóveda" })).toBeVisible();
  await expect(page.locator(".module-rail")).toBeHidden();
});
test("onboarding restore only offers replace and confirms a new master twice", async ({ page }) => {
  await page.goto("/"); const dialog = await preview(page, true);
  await expect(dialog.getByRole("radio")).toHaveCount(1);
  await expect(dialog.getByRole("radio", { name: /^Reemplazar/ })).toBeChecked();
  await dialog.getByRole("button", { name: "Continuar", exact: true }).click();
  const next = "Ficticia-Nueva-2026";
  await dialog.getByLabel("Nueva contraseña maestra", { exact: true }).fill(next);
  await dialog.getByLabel("Repite la nueva contraseña maestra", { exact: true }).fill("Distinta-Ficticia-2026");
  await dialog.getByRole("button", { name: "Reemplazar bóveda", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("Las contraseñas no coinciden");
  await dialog.getByLabel("Repite la nueva contraseña maestra", { exact: true }).fill(next);
  await dialog.getByRole("button", { name: "Reemplazar bóveda", exact: true }).click();
  await expect(dialog).toHaveAccessibleName("Restaurando… Kiitos se reiniciará");
  await expect(page.getByRole("heading", { name: "Desbloquea tu bóveda" })).toBeVisible();
  await page.getByLabel("Contraseña maestra", { exact: true }).fill(next);
  await page.getByRole("button", { name: "Desbloquear", exact: true }).click();
  await expect(page.locator(".app-shell")).toBeVisible();
});
test("wrong backup password can retry and Escape cancels cleanly with keyboard focus contained", async ({ page }) => {
  await settings(page); await page.getByRole("button", { name: "Restaurar respaldo", exact: true }).click();
  const dialog = page.getByRole("dialog"); await dialog.getByLabel("Contraseña del respaldo", { exact: true }).fill("Incorrecta");
  await dialog.getByRole("button", { name: "Ver vista previa", exact: true }).click();
  await expect(dialog.getByRole("alert")).toContainText("La contraseña no es correcta");
  await expect(dialog.getByLabel("Contraseña del respaldo", { exact: true })).toHaveValue("");
  await dialog.getByLabel("Contraseña del respaldo", { exact: true }).focus();
  for (let i = 0; i < 6; i++) { await page.keyboard.press("Tab"); expect(await dialog.evaluate(el => el.contains(document.activeElement))).toBe(true); }
  await page.keyboard.press("Escape"); await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: "Restaurar respaldo", exact: true }).click();
  await expect(page.getByRole("dialog").getByLabel("Contraseña del respaldo", { exact: true })).toHaveValue("");
});
for (const [theme, width, height] of [["dark", 1440, 900], ["light", 1440, 900], ["dark", 768, 1024]] as const) {
  test(`backup visual layout and clean runtime ${theme} ${width}`, async ({ page }) => {
    const errors: string[] = [], failed: string[] = [];
    page.on("pageerror", e => errors.push(e.message));
    page.on("console", message => { if (message.type() === "error") errors.push(message.text()); });
    page.on("requestfailed", req => failed.push(req.url()));
    page.on("response", response => { if (response.status() >= 400) failed.push(`${response.status()} ${response.url()}`); });
    await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme }); await settings(page);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.screenshot({ animations: "disabled", path: resolve(`../dev/evidence/backup-settings-${theme}-${width}.png`) });
    await page.getByRole("button", { name: "Crear respaldo", exact: true }).click();
    await expect(page.getByRole("dialog")).toBeVisible();
    await page.screenshot({ animations: "disabled", path: resolve(`../dev/evidence/backup-create-${theme}-${width}.png`) });
    await page.keyboard.press("Escape");
    const dialog = await preview(page);
    const box = await dialog.boundingBox(); expect(box!.x).toBeGreaterThanOrEqual(0); expect(box!.x + box!.width).toBeLessThanOrEqual(width);
    await page.screenshot({ animations: "disabled", path: resolve(`../dev/evidence/backup-preview-${theme}-${width}.png`) });
    await dialog.getByRole("button", { name: "Combinar", exact: true }).click(); await expect(dialog).toHaveAccessibleName("Respaldo combinado");
    await dialog.getByRole("button", { name: "Cerrar", exact: true }).last().click();
    expect(errors).toEqual([]); expect(failed).toEqual([]);
  });
}
