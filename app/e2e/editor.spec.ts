import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';

const fixtureUrl = '/?scenario=workspace&editorFixtures=1#/sftp';
async function start(page: Page) { await page.goto(fixtureUrl); await expect(page.getByRole('region', { name: 'Panel derecho' })).toBeVisible(); }
async function openFile(page: Page, name: string, side = 'Panel derecho', doubleClick = true) {
  const sftpTab = page.getByRole('tab', { name: 'SFTP', exact: true });
  if (await sftpTab.count()) await sftpTab.click();
  else await page.getByRole('button', { name: 'SFTP', exact: true }).first().click();
  const pane = page.getByRole('region', { name: side });
  if (doubleClick) await pane.getByRole('button', { name, exact: true }).dblclick();
  else { await pane.getByRole('checkbox', { name: `Seleccionar ${name}`, exact: true }).check(); await pane.getByRole('button', { name: 'Editar', exact: true }).click(); }
  await expect(page.getByRole('heading', { name, exact: true })).toBeVisible();
}
async function edit(page: Page, text: string) {
  const content = page.locator('.editor-view:visible .cm-content').first(); await content.click(); await page.keyboard.press('ControlOrMeta+a'); await page.keyboard.insertText(text);
  await expect(page.locator('.editor-view:visible .editor-status')).toContainText('Cambios sin guardar');
}
async function save(page: Page) { await page.locator('.editor-view:visible .cm-content').first().press('ControlOrMeta+s'); await expect(page.locator('.editor-view:visible .editor-status')).toContainText('Sin cambios'); }
async function sudoPassword(page: Page, correct = true) {
  const dialog = page.getByRole('dialog', { name: 'Permisos de administrador', exact: true });
  await dialog.getByLabel('Contraseña sudo', { exact: true }).fill(correct ? ['Ficticia', 'Sudo', '2026'].join('-') : 'incorrecta-ficticia');
  await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
}
test('toolbar Guardar con sudo is named, keyboard-operable, and saves through the shared prompt', async ({ page }) => {
  await start(page); await openFile(page, 'config.json');
  const button = page.locator('.editor-toolbar').getByRole('button', { name: 'Guardar con sudo', exact: true });
  await expect(button).toBeDisabled();
  await edit(page, '{"toolbar":true}\n'); await expect(button).toBeEnabled();
  await button.focus(); await expect(button).toBeFocused();
  await page.screenshot({ animations: 'disabled', path: resolve('../dev/evidence/editor-sudo-toolbar-close.png') });
  await page.keyboard.press('Enter');
  const prompt = page.getByRole('dialog', { name: 'Permisos de administrador', exact: true });
  await expect(prompt).toBeVisible();
  await prompt.getByLabel('Contraseña sudo', { exact: true }).fill(['Ficticia', 'Sudo', '2026'].join('-'));
  await page.keyboard.press('Enter');
  await expect(prompt).toHaveCount(0);
  await expect(page.locator('.editor-status')).toContainText('Sin cambios');
  await expect(page.locator('.editor-view .chip')).toContainText('sudo');
});

for (const [theme, width, height] of [['dark', 1440, 900], ['light', 1440, 900], ['dark', 768, 1024], ['light', 768, 1024], ['dark', 390, 844]] as const) {
  test(`quit confirmation keeps focus, blocks background saves and handles quit errors ${theme} ${width}`, async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme });
    await start(page); await openFile(page, 'config.json'); await edit(page, '{"unsaved":true}\n');
    await page.evaluate(() => {
      const runtime = window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
        __quitReview: { commands: string[]; reject: boolean; defer: boolean; release?: () => void };
      };
      runtime.__quitReview = { commands: [], reject: false, defer: false };
      const invoke = runtime.__TAURI_INTERNALS__.invoke;
      runtime.__TAURI_INTERNALS__.invoke = (command, args) => {
        runtime.__quitReview.commands.push(command);
        if (command === 'app_quit') {
          if (runtime.__quitReview.reject) return Promise.reject({ code: 'io', detail: 'Fallo ficticio al salir' });
          if (runtime.__quitReview.defer) return new Promise(resolve => { runtime.__quitReview.release = () => resolve(undefined); });
        }
        return invoke(command, args);
      };
    });
    const requestQuit = () => page.evaluate(() => (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: object) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'app://quit-requested', payload: null }));
    const toolbar = page.locator('.editor-toolbar').getByRole('button', { name: 'Guardar con sudo', exact: true });
    await toolbar.focus(); await requestQuit();
    const dialog = page.getByRole('dialog', { name: '¿Salir sin guardar?', exact: true });
    await expect(dialog).toBeVisible(); await expect(dialog).toHaveAttribute('aria-modal', 'true');
    await expect.poll(() => dialog.evaluate(el => el.contains(document.activeElement))).toBe(true);
    for (let i = 0; i < 6; i++) { await page.keyboard.press('Tab'); expect(await dialog.evaluate(el => el.contains(document.activeElement))).toBe(true); }
    await page.keyboard.press('ControlOrMeta+s');
    await expect(page.locator('.editor-status')).toContainText('Cambios sin guardar');
    expect(await page.evaluate(() => (window as unknown as { __quitReview: { commands: string[] } }).__quitReview.commands.includes('editor_save'))).toBe(false);
    await page.locator('.toast:not(.error) button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click()));
    const box = await dialog.boundingBox(); expect(box!.x).toBeGreaterThanOrEqual(0); expect(box!.x + box!.width).toBeLessThanOrEqual(width);
    await page.screenshot({ animations: 'disabled', path: resolve(`../dev/evidence/editor-quit-${theme}-${width}-close.png`) });
    await page.keyboard.press('Escape'); await expect(dialog).toHaveCount(0); await expect(toolbar).toBeFocused();
    await requestQuit(); await dialog.getByRole('button', { name: 'Cancelar', exact: true }).focus(); await page.keyboard.press('Enter'); await expect(dialog).toHaveCount(0);
    await requestQuit();
    await page.evaluate(() => { (window as unknown as { __quitReview: { reject: boolean } }).__quitReview.reject = true; });
    const discard = dialog.getByRole('button', { name: 'Salir sin guardar', exact: true });
    await discard.focus(); await page.keyboard.press('Enter');
    await expect(page.locator('.toast.error')).toContainText('Fallo ficticio al salir'); await expect(dialog).toBeVisible(); await expect(discard).toBeEnabled();
    await page.evaluate(() => { const review = (window as unknown as { __quitReview: { reject: boolean; defer: boolean } }).__quitReview; review.reject = false; review.defer = true; });
    await discard.focus(); await page.keyboard.press('Enter'); await page.keyboard.press('Enter');
    await expect(discard).toBeDisabled();
    expect(await page.evaluate(() => (window as unknown as { __quitReview: { commands: string[] } }).__quitReview.commands.filter(cmd => cmd === 'app_quit').length)).toBe(2);
    await page.evaluate(() => (window as unknown as { __quitReview: { release: () => void } }).__quitReview.release());
    await expect(dialog).toHaveCount(0); expect(errors).toEqual([]);
  });
}
test('legacy nginx folding works; local files do not offer remote-only validation', async ({ page }) => {
  await start(page); await openFile(page, 'nginx.conf');
  await page.locator('.cm-foldGutter').getByTitle('Plegar línea', { exact: true }).first().click();
  await expect(page.locator('.cm-foldPlaceholder')).toHaveCount(1);
  await page.locator('.cm-foldGutter .cm-gutterElement:visible').getByTitle('Desplegar línea', { exact: true }).first().click();
  await expect(page.locator('.cm-foldPlaceholder')).toHaveCount(0);
  await openFile(page, 'nginx.conf', 'Panel izquierdo');
  await expect(page.locator('.editor-view:visible .cm-content')).toBeVisible();
  await expect(page.locator('.editor-view:visible').getByRole('button', { name: 'Validar configuración', exact: true })).toHaveCount(0);
  await openFile(page, 'app.log');
  await expect(page.locator('.editor-view:visible .cm-content')).toBeVisible();
});
test('remote and local files: edit, shortcut save, reopen saved content, search, wrap and dirty close', async ({ page }) => {
  await start(page); await openFile(page, 'config.json');
  await edit(page, '{"demo": "guardado"}\n'); await save(page);
  await edit(page, '{"demo": "sin guardar"}');
  await page.getByRole('button', { name: 'Cerrar pestaña config.json', exact: true }).click();
  await expect(page.getByRole('dialog', { name: 'Hay cambios sin guardar' })).toBeVisible(); await page.keyboard.press('Escape');
  await expect(page.getByRole('heading', { name: 'config.json', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Cerrar pestaña config.json', exact: true }).click();
  await page.getByRole('button', { name: 'Descartar y cerrar', exact: true }).click();
  await openFile(page, 'config.json'); await expect(page.locator('.editor-view:visible .cm-content')).toContainText('guardado');
  await page.getByRole('button', { name: 'Ajustar líneas', exact: true }).click(); await expect(page.getByRole('button', { name: 'Ajustar líneas' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Buscar y reemplazar', exact: true }).click(); await expect(page.locator('.cm-search')).toBeVisible();
  await page.keyboard.press('Escape'); await page.getByRole('button', { name: 'Ir a línea', exact: true }).click(); await expect(page.getByRole('textbox', { name: 'Ir a la línea:', exact: true })).toBeVisible(); await page.keyboard.press('Escape');
  await openFile(page, 'crlf.properties', 'Panel izquierdo', false); await edit(page, 'name=Modificado\nenabled=true\n'); await save(page);
  await page.getByRole('button', { name: 'Cerrar pestaña crlf.properties', exact: true }).click(); await openFile(page, 'crlf.properties', 'Panel izquierdo', false);
  await expect(page.locator('.editor-view:visible .editor-status')).toContainText('CRLF'); await expect(page.locator('.editor-view:visible .cm-content')).toContainText('Modificado');
});
test('conflict can cancel, reload external content, or explicitly overwrite it and retain the new hash', async ({ page }) => {
  await start(page); await openFile(page, 'conflict.json'); await edit(page, '{"local":true}\n');
  await page.keyboard.press('ControlOrMeta+s'); const diff = page.getByRole('dialog', { name: 'El archivo cambió en el servidor' });
  await expect(diff.locator('.cm-mergeView')).toBeVisible(); await expect(diff).toContainText('cambio-externo');
  await diff.getByRole('button', { name: 'Cancelar', exact: true }).click(); await expect(page.locator('.editor-status')).toContainText('Cambios sin guardar');
  await page.keyboard.press('ControlOrMeta+s'); await diff.getByRole('button', { name: 'Recargar', exact: true }).click();
  await expect(page.locator('.editor-view .cm-content')).toContainText('cambio-externo');
  await page.getByRole('button', { name: 'Cerrar pestaña conflict.json', exact: true }).click(); await page.reload(); await openFile(page, 'conflict.json');
  await edit(page, '{"local":true}\n'); await page.keyboard.press('ControlOrMeta+s'); await diff.getByRole('button', { name: 'Sobrescribir', exact: true }).click();
  await expect(diff).toHaveCount(0); await expect(page.locator('.editor-status')).toContainText('Sin cambios');
  await edit(page, '{"local":2}\n'); await save(page); await expect(diff).toHaveCount(0);
});
test('sudo open prompts, rejects incorrect password in dialog, retries and saves; sudo save works independently', async ({ page }) => {
  await start(page); await openFile(page, 'sudo.conf'); await page.getByRole('button', { name: 'Abrir con sudo', exact: true }).click();
  const prompt = page.getByRole('dialog', { name: 'Permisos de administrador', exact: true });
  await prompt.getByLabel('Contraseña sudo', { exact: true }).focus();
  for (let i = 0; i < 6; i++) { await page.keyboard.press('Tab'); expect(await prompt.evaluate(el => el.contains(document.activeElement))).toBe(true); }
  await sudoPassword(page, false); await expect(page.getByRole('dialog').getByRole('alert')).toContainText('La contraseña sudo no es correcta');
  await expect(page.getByLabel('Contraseña sudo', { exact: true })).toHaveValue('');
  await page.getByLabel('Recordar en la bóveda').check(); await sudoPassword(page);
  await expect(page.getByRole('dialog')).toHaveCount(0); await edit(page, '# Guardado con sudo\n'); await save(page);
  await page.reload(); await openFile(page, 'sudo-save.conf'); await edit(page, '# Nuevo contenido\n'); await page.keyboard.press('ControlOrMeta+s');
  await page.getByRole('dialog').getByRole('button', { name: 'Guardar con sudo', exact: true }).click(); await sudoPassword(page); await expect(page.locator('.editor-status')).toContainText('Sin cambios');
});
test('large-file confirmation, binary rejection and non-UTF8 read-only banner', async ({ page }) => {
  await start(page); await openFile(page, 'large.log', 'Panel derecho', false);
  await expect(page.getByRole('dialog', { name: 'Archivo grande' })).toContainText('6.0 MB'); await page.getByRole('button', { name: 'Abrir de todos modos', exact: true }).click();
  await expect(page.locator('.editor-view:visible .cm-content')).toBeVisible();
  await openFile(page, 'binary.bin', 'Panel derecho', false); await expect(page.locator('.editor-view:visible [role=alert]')).toContainText('Este archivo es binario');
  await openFile(page, 'readonly.ini'); await expect(page.locator('.editor-view:visible')).toContainText('solo lectura');
  await expect(page.locator('.editor-view:visible .cm-content')).toHaveAttribute('contenteditable', 'false'); await expect(page.locator('.editor-view:visible').getByRole('button', { name: /Guardar/ }).first()).toBeDisabled();
});
test('JSON/YAML warnings allow correction or explicit save; remote validation failure restores .bak', async ({ page }) => {
  await start(page); await openFile(page, 'config.json'); await edit(page, '{'); await page.keyboard.press('ControlOrMeta+s');
  await expect(page.getByRole('dialog', { name: 'Revisa la sintaxis' })).toBeVisible(); await page.getByRole('button', { name: 'Guardar de todos modos', exact: true }).click();
  await expect(page.locator('.editor-view:visible .editor-status')).toContainText('Sin cambios');
  await openFile(page, 'compose.yaml'); await edit(page, 'services: ['); await page.keyboard.press('ControlOrMeta+s');
  await expect(page.getByRole('dialog', { name: 'Revisa la sintaxis' })).toBeVisible(); await page.keyboard.press('Escape');
  await edit(page, 'services: {}\n'); await save(page);
  await openFile(page, 'nginx.conf'); await edit(page, 'INVALID;\n'); await save(page);
  await page.getByRole('button', { name: 'Validar configuración', exact: true }).first().click(); await expect(page.locator('.editor-validation')).toContainText('La validación falló');
  await page.getByRole('button', { name: 'Restaurar copia .bak', exact: true }).click(); await page.getByRole('dialog').getByRole('button', { name: 'Restaurar copia .bak', exact: true }).click();
  await expect(page.locator('.editor-view:visible .cm-content')).toContainText('worker_connections'); await expect(page.locator('.editor-view:visible .editor-status')).toContainText('Sin cambios');
});
test('backup setting is enabled by default and persists; audit filters host, module, errors and text', async ({ page }) => {
  await start(page); await page.getByRole('button', { name: 'Ajustes', exact: true }).first().click(); await page.getByRole('button', { name: 'General', exact: true }).click();
  const backup = page.getByRole('checkbox', { name: 'Crear copia .bak al guardar', exact: true }); await expect(backup).toBeChecked(); await backup.uncheck();
  await page.reload(); await page.getByRole('button', { name: 'General', exact: true }).click(); await expect(backup).not.toBeChecked();
  await page.getByRole('button', { name: 'Registro de acciones', exact: true }).click(); const log = page.locator('.action-log'); await expect(log.locator('tbody tr')).toHaveCount(3);
  await log.getByRole('combobox', { name: 'Host', exact: true }).selectOption('web-01'); await expect(log.locator('tbody tr')).toHaveCount(2);
  await log.getByRole('combobox', { name: 'Módulo', exact: true }).selectOption('editor'); await expect(log.locator('tbody tr')).toHaveCount(1);
  await log.getByLabel('Buscar en acciones', { exact: true }).fill('no-coincide'); await expect(log.locator('tbody tr')).toHaveCount(0);
  await log.getByLabel('Buscar en acciones', { exact: true }).fill(''); await log.getByRole('combobox', { name: 'Host', exact: true }).selectOption(''); await log.getByRole('combobox', { name: 'Módulo', exact: true }).selectOption('');
  await log.getByLabel('Solo errores', { exact: true }).check(); await expect(log.locator('tbody tr')).toHaveCount(1); await expect(log).toContainText('nginx.service');
  await openFile(page, 'nginx.conf'); await edit(page, 'INVALID;\n'); await save(page);
  await page.getByRole('button', { name: 'Validar configuración', exact: true }).first().click();
  await expect(page.locator('.editor-validation')).toContainText('La validación falló');
  await expect(page.getByRole('button', { name: 'Restaurar copia .bak', exact: true })).toHaveCount(0);
});
test('log component pauses display, resumes, searches, exports, handles sudo end event and stops on unmount', async ({ page }) => {
  const commands: string[] = [];
  await page.goto('/?scenario=workspace&logStory=1'); await expect(page.locator('.log-line')).not.toHaveCount(0);
  await page.getByRole('button', { name: 'Pausar', exact: true }).click(); const initial = await page.locator('.log-line').count();
  await expect(page.getByText('Flujo ficticio finalizado')).toBeVisible(); expect(await page.locator('.log-line').count()).toBe(initial);
  await page.getByRole('button', { name: 'Reanudar', exact: true }).click(); await expect(page.locator('.log-line')).toHaveCount(12);
  await page.getByRole('textbox', { name: 'Buscar en logs', exact: true }).fill('ERROR'); await expect(page.locator('.log-line')).toHaveCount(4);
  const download = page.waitForEvent('download'); await page.getByRole('button', { name: 'Exportar logs', exact: true }).click(); expect((await download).suggestedFilename()).toBe('kiitos-logs.txt');
  await page.getByLabel('Simular fuente con sudo').check(); await sudoPassword(page); await expect(page.getByRole('dialog')).toHaveCount(0); await expect(page.locator('.log-line')).not.toHaveCount(0);
  await page.evaluate(() => {
    const runtime = window as unknown as { __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> }; __observedCommands?: string[] };
    const invoke = runtime.__TAURI_INTERNALS__.invoke; runtime.__observedCommands = [];
    runtime.__TAURI_INTERNALS__.invoke = (command, args) => { runtime.__observedCommands!.push(command); return invoke(command, args); };
  });
  await page.getByRole('button', { name: 'Bloquear bóveda', exact: true }).click(); await expect(page.locator('.log-story')).toHaveCount(0);
  commands.push(...await page.evaluate(() => (window as unknown as { __observedCommands: string[] }).__observedCommands)); expect(commands).toContain('log_stream_stop');
});

for (const [theme, width, height] of [['dark', 1440, 900], ['light', 1440, 900], ['dark', 768, 1024], ['light', 768, 1024]] as const) {
  test(`server actions visual ${theme} ${width}`, async ({ page }) => {
    const errors: string[] = [], failures: string[] = [];
    page.on('pageerror', e => errors.push(e.message)); page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); }); page.on('requestfailed', r => { if (r.failure()?.errorText !== 'net::ERR_ABORTED') failures.push(r.url()); }); page.on('response', r => { if (r.status() >= 400) failures.push(`${r.status()} ${r.url()}`); });
    await page.setViewportSize({ width, height }); await page.emulateMedia({ colorScheme: theme }); await start(page);
    const shot = async (name: string) => {
      await page.locator('.toast:not(.error) button').evaluateAll(buttons => buttons.forEach(button => (button as HTMLElement).click()));
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      await page.screenshot({ animations: 'disabled', path: resolve(`../dev/evidence/server-${name}-${theme}-${width}.png`) });
    };
    await openFile(page, 'nginx.conf'); await expect(page.locator('.editor-view .cm-content')).toBeVisible(); await shot('editor');
    await openFile(page, 'conflict.json'); await edit(page, '{"demo":true}\n'); await page.keyboard.press('ControlOrMeta+s'); await expect(page.locator('.cm-mergeView')).toBeVisible(); await shot('conflict'); await page.keyboard.press('Escape');
    await openFile(page, 'sudo.conf'); await page.getByRole('button', { name: 'Abrir con sudo', exact: true }).click(); await expect(page.getByLabel('Contraseña sudo', { exact: true })).toBeVisible(); await shot('sudo'); await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Ajustes', exact: true }).first().click(); await page.getByRole('button', { name: 'Registro de acciones', exact: true }).click(); await expect(page.locator('.action-log tbody tr')).toHaveCount(3); await shot('audit');
    await page.goto('/?scenario=workspace&logStory=1'); await expect(page.locator('.log-line')).not.toHaveCount(0); await shot('logs');
    expect(errors).toEqual([]); expect(failures).toEqual([]);
  });
}
