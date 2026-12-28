import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';

const evidence = resolve('../dev/evidence/languages');
const fixturePassword = ['Ficticia', 'Idiomas', '2026'].join('-');
async function shot(page: Page, name: string) { await page.screenshot({ path: resolve(evidence, `${name}.png`), animations: 'disabled' }); }
async function settle(page: Page) {
  await expect(page.locator('.workspace-content h1:visible').first()).toBeVisible();
  for (const chart of await page.locator('.metric-chart-container').all()) await expect(chart).toHaveAttribute('aria-busy', 'false');
  await page.evaluate(() => document.fonts.ready);
}
async function fits(page: Page) {
  expect(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)).toBe(false);
  expect(await page.locator('.workspace-content').evaluate(el => el.scrollWidth > el.clientWidth)).toBe(false);
  expect(await page.locator('.p-button:visible').evaluateAll(elements => elements.filter(el => el.scrollWidth > el.clientWidth + 2).map(el => el.textContent))).toEqual([]);
  for (const dialog of await page.getByRole('dialog').all()) {
    const box = (await dialog.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0); expect(box.x + box.width).toBeLessThanOrEqual(page.viewportSize()!.width + 1);
    expect(box.y).toBeGreaterThanOrEqual(0); expect(box.y + box.height).toBeLessThanOrEqual(page.viewportSize()!.height + 1);
  }
}
async function english(page: Page) {
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  // Fixture names and remote output deliberately retain their original language.
  const texts = await page.locator('h1:visible,h2:visible:not(.minecraft-server h2, .vnc-card h2),.module-rail button:visible,.settings-nav:visible,.p-button:visible,label.field > span:first-child:visible,.p-dialog-header:visible,.check-state:visible,.editor-status:visible').allTextContents();
  expect(texts.join('\n')).not.toMatch(/\b(?:Ajustes|Llaves|Bóveda|Monitoreo|Automatizaciones|Túneles|Identidades|Guardar|Cancelar|Contraseña|Apariencia|Conexión|Caído|Pausado|Reintentando|Nueva|Crear|Cerrar|Cambios sin guardar)\b/);
  expect(texts.join('\n')).not.toMatch(/\b(?:app|settings|monitoring|editor|system|vnc)\.[a-zA-Z]+\b/);
}
for (const [systemLocale, language, title] of [['en-US', 'en', 'Create your vault'], ['es-MX', 'es', 'Crea tu bóveda'], ['fr-FR', 'en', 'Create your vault']] as const) {
  test(`first paint follows system ${systemLocale}`, async ({ page }) => {
    await page.addInitScript(() => {
      const seen: string[] = []; Object.assign(window, { __firstPaint: seen });
      new MutationObserver(() => { const heading = document.querySelector('.vault-screen h1'); if (heading) seen.push(heading.textContent || ''); }).observe(document, { childList: true, subtree: true, characterData: true });
    });
    await page.goto(`/?language=system&systemLocale=${systemLocale}`);
    await expect(page.getByRole('heading', { name: title, exact: true })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    expect(await page.evaluate(() => [...new Set((window as unknown as { __firstPaint: string[] }).__firstPaint)])).toEqual([title]);
    await shot(page, `first-run-${systemLocale}`);
  });
}
test('first-run language preserves typed passwords, persists and translates restore; normal unlock has no selector', async ({ page }) => {
  await page.goto('/?language=system&systemLocale=en-US');
  await page.getByLabel('Master password', { exact: true }).fill(fixturePassword);
  await page.getByLabel('Repeat the password', { exact: true }).fill(fixturePassword);
  await page.getByRole('combobox', { name: 'Language', exact: true }).selectOption('es');
  await expect(page.getByRole('heading', { name: 'Crea tu bóveda', exact: true })).toBeVisible();
  await expect(page.getByLabel('Contraseña maestra', { exact: true })).toHaveValue(fixturePassword);
  await expect(page.getByLabel('Repite la contraseña', { exact: true })).toHaveValue(fixturePassword);
  expect(await page.evaluate(() => JSON.parse(sessionStorage.getItem('kiitos-mock-settings')!).language)).toBe('es');
  await page.getByRole('combobox', { name: 'Idioma', exact: true }).selectOption('en');
  await page.getByRole('button', { name: 'Restore from a backup', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveAccessibleName('Restore backup');
  await expect(page.getByRole('dialog').getByLabel('Backup password', { exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByLabel('Master password', { exact: true })).toHaveValue(fixturePassword);
  await page.reload(); await expect(page.getByRole('combobox', { name: 'Language', exact: true })).toHaveValue('en');
  await page.goto('/?scenario=locked&language=en&systemLocale=en-US');
  await expect(page.getByRole('heading', { name: 'Unlock your vault', exact: true })).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'Language', exact: true })).toHaveCount(0);
});
test('startup locale failure falls back to Spanish', async ({ page }) => {
  await page.goto('/?language=system&systemLocale=en-US&localeFailure=1');
  await expect(page.getByRole('heading', { name: 'Crea tu bóveda', exact: true })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'es');
});
test('settings previews language, reverts unsaved selection, saves live with terminal/editor/Zabbix state and persists', async ({ page }) => {
  await page.goto('/?scenario=workspace&editorFixtures=1#/sftp');
  await page.getByRole('region', { name: 'Panel derecho' }).getByRole('button', { name: 'config.json', exact: true }).dblclick();
  const content = page.locator('.editor-view:visible .cm-content');
  await content.fill('{"unsaved-language":true}\n');
  await expect(page.locator('.editor-status')).toContainText('Cambios sin guardar');
  await page.getByRole('button', { name:'Buscar y reemplazar', exact:true }).click();
  await page.locator('.cm-search input[name=search]').fill('unsaved-language');
  await page.getByRole('button', { name:'Ir a línea', exact:true }).click();
  await page.locator('.cm-goto-line input').fill('1:5');
  await page.getByRole('button', { name: 'Terminal local', exact: true }).click();
  await expect(page.locator('.terminal-pane .xterm')).toBeVisible();
  await expect(page.locator('.cm-goto-line input')).toHaveValue('1:5');
  const before = await page.evaluate(async () => {
    const source = '/src/stores/workspace.ts'; const { useWorkspace } = await import(source); return useWorkspace().tabs.filter((tab: { kind: string }) => ['terminal','editor'].includes(tab.kind)).map((tab: { id: string; panes?: { sessionId?: string }[] }) => ({ id:tab.id, session:tab.panes?.[0]?.sessionId }));
  });
  await page.getByRole('button', { name: 'Zabbix', exact: true }).first().click();
  await page.getByRole('textbox', { name: 'Filtrar por host…' }).fill('web-02');
  await page.getByRole('button', { name: 'Ajustes', exact: true }).first().click();
  await page.getByRole('button', { name: 'Apariencia', exact: true }).click();
  await page.getByRole('combobox', { name: 'Idioma', exact: true }).selectOption('en');
  await expect(page.getByRole('heading', { name: 'Settings', exact: true, level: 1 })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Local terminal', exact: true })).toBeVisible();
  await page.getByRole('tab', { name: 'Zabbix', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Filtrar por host…' })).toHaveValue('web-02');
  await expect(page.locator('.cm-goto-line input')).toHaveValue('1:5');
  await page.getByRole('tab', { name: 'Ajustes', exact: true }).click();
  await page.getByRole('combobox', { name: 'Idioma', exact: true }).selectOption('en');
  await page.getByRole('button', { name: 'Save settings', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Changes saved' })).toBeVisible();
  await expect(page.locator('.cm-goto-line input')).toHaveValue('1:5');
  await page.getByRole('button', { name: 'Security', exact: true }).click();
  await expect(page.locator('.cm-goto-line input')).toHaveValue('1:5');
  await expect(page.getByRole('combobox', { name: 'Lock when inactive', exact: true })).toContainText('15 minutes');
  await page.getByRole('tab', { name: /config.json/ }).click();
  await expect(page.locator('.editor-status')).toContainText('Unsaved changes');
  await expect(page.locator('.editor-view:visible .cm-content')).toHaveText('{"unsaved-language":true}');
  await expect(page.locator('.editor-view:visible .cm-content')).toHaveAttribute('aria-label', 'File contents');
  await expect(page.locator('.cm-search input[name=search]')).toHaveValue('unsaved-language');
  await expect(page.locator('.cm-goto-line input')).toHaveValue('1:5');
  await expect(page.locator('.cm-goto-line label')).toContainText('Go to line');
  await expect(page.locator('.cm-search label').filter({ hasText: 'match case' })).toBeVisible();
  await page.getByRole('tab', { name: 'Local terminal', exact: true }).click();
  await expect(page.locator('.xterm-helper-textarea:visible')).toHaveAttribute('aria-label', 'Terminal input');
  const after = await page.evaluate(async () => {
    const source = '/src/stores/workspace.ts'; const { useWorkspace } = await import(source); return useWorkspace().tabs.filter((tab: { kind: string }) => ['terminal','editor'].includes(tab.kind)).map((tab: { id: string; panes?: { sessionId?: string }[] }) => ({ id:tab.id, session:tab.panes?.[0]?.sessionId }));
  });
  expect(after).toEqual(before);
  await page.getByRole('tab', { name: 'Zabbix', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Filter by host…' })).toHaveValue('web-02');
  await shot(page, 'live-tabs-en');
  page.on('dialog', dialog => dialog.accept());
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.getByRole('heading', { name: 'Settings', exact: true, level: 1 })).toBeVisible();
});

const modules = ['hosts','keys','sftp','docker','system','minecraft','desktops','monitoring','zabbix','automations','settings','portable','tunnels','identities','known'];
const createDialogs: Record<string,string> = { hosts:'New host',keys:'Generate key',minecraft:'Add server',desktops:'Add desktop',monitoring:'New monitor',zabbix:'New Zabbix server',tunnels:'New tunnel',identities:'Create' };
for (const colorScheme of ['dark','light'] as const) for (const viewport of [{width:1440,height:900},{width:1100,height:720},{width:390,height:844}]) {
  test.describe(`English ${colorScheme} ${viewport.width}`, () => {
    test.use({ colorScheme, viewport });
    test('all modules, creation dialogs and settings sections fit and use English', async ({ page }) => {
      test.setTimeout(120000);
      const errors: string[] = [], failed: string[] = [];
      page.on('pageerror', error => errors.push(error.message));
      page.on('console', message => { if (message.type() === 'error' || message.text().includes('[intlify]') || message.text().includes('[Vue warn]')) errors.push(message.text()); });
      page.on('requestfailed', request => failed.push(request.url()));
      page.on('response', response => { if (response.status() >= 400) failed.push(response.url()); });
      for (const module of modules) {
        await page.goto(`/?scenario=workspace&language=en#/${module}`); await settle(page);
        if (viewport.width === 390 && await page.getByRole('button', { name: 'Collapse sidebar', exact: true }).isVisible()) await page.getByRole('button', { name: 'Collapse sidebar', exact: true }).click();
        await fits(page); await english(page); await shot(page, `${module}-${colorScheme}-${viewport.width}`);
        if (createDialogs[module]) {
          await page.getByRole('button', { name: createDialogs[module], exact: true }).click();
          await expect(page.getByRole('dialog')).toBeVisible();
          await fits(page); await english(page); await shot(page, `${module}-dialog-${colorScheme}-${viewport.width}`);
          await page.keyboard.press('Escape'); await expect(page.getByRole('dialog')).toHaveCount(0);
        }
        const reviewDialog = async (name: string) => {
          await expect(page.getByRole('dialog')).toBeVisible();
          await fits(page); await english(page); await shot(page, `${module}-${name}-${colorScheme}-${viewport.width}`);
          await page.keyboard.press('Escape'); await expect(page.getByRole('dialog')).toHaveCount(0);
        };
        if (module === 'keys') for (const action of ['Import','Rename key','Export private key','Deploy to a host','Delete']) {
          await page.locator('.keys-view').getByRole('button', { name:action, exact:true }).click(); await reviewDialog(action.replaceAll(' ','-'));
        }
        if (module === 'docker') {
          await page.locator('.docker-container').first().getByRole('button',{name:'Stop',exact:true}).click(); await reviewDialog('stop-container');
          await page.getByRole('button',{name:'Update (pull + up -d)',exact:true}).first().click(); await reviewDialog('update-project');
          await page.locator('.docker-container').first().getByRole('button',{name:'View logs',exact:true}).click();
          await expect(page.locator('.docker-log-panel')).toBeVisible(); await fits(page); await english(page); await shot(page, `docker-logs-${colorScheme}-${viewport.width}`);
        }
        if (module === 'monitoring') for (const action of ['Edit','Maintenance','Delete','Alert channels']) {
          await page.locator('.monitoring-view').getByRole('button',{name:action,exact:true}).click(); await reviewDialog(action.replaceAll(' ','-'));
        }
        if (module === 'system') {
          await page.getByRole('tab', { name: 'Services', exact: true }).click();
          await page.getByTestId('unit-nginx.service').getByRole('button',{name:'nginx.service',exact:true}).click();
          await page.locator('.system-unit-detail').getByRole('button',{name:'Restart',exact:true}).click();
          await expect(page.getByRole('dialog')).toContainText('You are about to restart the unit nginx.service on web-01.'); await reviewDialog('restart-service');
          await page.getByRole('tab',{name:'Logs',exact:true}).click(); await fits(page); await english(page); await shot(page, `system-logs-${colorScheme}-${viewport.width}`);
          await page.getByRole('combobox',{name:'Log source',exact:true}).selectOption('file');
          await page.getByRole('button',{name:'Save favorite file',exact:true}).click(); await reviewDialog('favorite');
        }
        if (module === 'minecraft') {
          const server = page.locator('.minecraft-server').first();
          await server.getByRole('button',{name:/^Edit /}).click(); await reviewDialog('edit-server');
          await server.getByRole('button',{name:/^Delete /}).click(); await reviewDialog('delete-server');
          await server.getByRole('button',{name:'Open console',exact:true}).click();
          await expect(page.locator('.minecraft-console-view')).toBeVisible(); await fits(page); await english(page); await shot(page, `minecraft-console-${colorScheme}-${viewport.width}`);
        }
        if (module === 'desktops') {
          const desktop = page.locator('.vnc-card').first();
          await desktop.getByRole('button',{name:/^Edit /}).click(); await reviewDialog('edit-desktop');
          await desktop.getByRole('button',{name:/^Delete /}).click(); await reviewDialog('delete-desktop');
        }
        if (module === 'zabbix') {
          await page.getByRole('button',{name:'Servers',exact:true}).click(); await reviewDialog('servers');
          await page.getByRole('checkbox',{name:'Select all visible problems',exact:true}).check();
          for (const action of ['Acknowledge','Close problems']) {
            await page.locator('.zabbix-selection').getByRole('button',{name:action,exact:true}).click(); await reviewDialog(action.replaceAll(' ','-'));
          }
        }
        if (module === 'settings') {
          for (const section of ['Security','Backup','Action log','Appearance','Modules','Terminal','General','About']) {
            const collapsed = await page.locator('.context-sidebar').isHidden();
            if (collapsed) await page.getByRole('combobox', { name:'Settings section', exact:true }).selectOption({ label:section });
            else await page.locator('.context-sidebar').getByRole('button', { name:section,exact:true }).click();
            await fits(page); await english(page); await shot(page, `settings-${section.replaceAll(' ','-')}-${colorScheme}-${viewport.width}`);
            if (section === 'Security') {
              await page.getByRole('button',{name:'Change master password',exact:true}).click(); await fits(page); await english(page); await shot(page, `settings-password-${colorScheme}-${viewport.width}`); await page.keyboard.press('Escape');
            }
            if (section === 'Backup') {
              for (const action of ['Create backup','Restore backup']) {
                await page.getByRole('button',{name:action,exact:true}).click(); await fits(page); await english(page); await shot(page, `${action.replaceAll(' ','-')}-${colorScheme}-${viewport.width}`);
                if (action === 'Restore backup') {
                  await page.getByRole('dialog').getByLabel('Backup password',{exact:true}).fill(['Ficticia','Respaldo','2026'].join('-'));
                  await page.getByRole('dialog').getByRole('button',{name:'Show preview',exact:true}).click();
                  await expect(page.getByRole('dialog')).toContainText('December 22, 2026'); await fits(page); await english(page); await shot(page, `backup-preview-${colorScheme}-${viewport.width}`);
                  await page.getByRole('dialog').getByRole('radio',{name:/^Replace/}).check();
                  await page.getByRole('dialog').getByRole('button',{name:'Continue',exact:true}).click();
                  await fits(page); await english(page); await shot(page, `backup-confirm-${colorScheme}-${viewport.width}`);
                }
                await page.keyboard.press('Escape');
              }
            }
          }
        }
      }
      expect(errors).toEqual([]); expect(failed).toEqual([]);
    });
  });
}
