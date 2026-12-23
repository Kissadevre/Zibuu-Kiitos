import { test, expect, type Page } from '@playwright/test';
import { resolve } from 'node:path';
const evidence = resolve('..', 'dev', 'evidence');
async function open(page: Page, module: string, scenario = 'workspace') { await page.emulateMedia({ colorScheme: 'dark' }); await page.goto(`/?scenario=${scenario}#/${module}`); await expect(page.locator('.app-shell')).toBeVisible(); await expect(page.locator(module === 'hosts' ? '.hosts-layout' : `.${module}-view`)).toBeVisible(); }
async function shot(page: Page, name: string) { await page.locator('.toast:not(.error) button').evaluateAll(buttons=>buttons.forEach(button=>(button as HTMLElement).click())); await page.screenshot({ path: resolve(evidence, `${name}.png`) }); }
async function light(page: Page, module: string) { await page.getByRole('button', { name: 'Ajustes', exact: true }).first().click(); await page.getByRole('button', { name: 'Apariencia', exact: true }).click(); await page.getByLabel('Tema', { exact: true }).selectOption('light'); await page.getByRole('button', { name: 'Guardar ajustes', exact: true }).click(); await page.getByRole('button', { name: module, exact: true }).first().click(); await expect(page.locator('html')).not.toHaveClass(/dark/); }
test('SFTP: multi-select, sorting, hidden files, folder operations, chmod, bookmark, conflict and queue controls', async ({ page }) => {
    await open(page, 'sftp');
    const left = page.getByRole('region', { name: 'Panel izquierdo' }), right = page.getByRole('region', { name: 'Panel derecho' });
    await expect(left.getByRole('button', { name: '.env', exact: true })).toHaveCount(0);
    await page.getByRole('checkbox', { name: 'Mostrar archivos ocultos', exact: true }).check();
    await expect(left.getByRole('button', { name: '.env', exact: true })).toBeVisible();
    await left.getByRole('button', { name: 'Tamaño', exact: true }).click();
    await expect(left.getByRole('columnheader', { name: /Tamaño/ })).toHaveAttribute('aria-sort', 'ascending');
    await left.getByRole('button', { name: 'Nueva carpeta', exact: true }).click();
    let dialog = page.getByRole('dialog');
    await dialog.getByLabel('Nombre', { exact: true }).fill('entregas');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(left.getByRole('button', { name: 'entregas', exact: true })).toBeVisible();
    await left.getByRole('checkbox', { name: 'Seleccionar entregas', exact: true }).check();
    await left.getByRole('button', { name: 'Renombrar', exact: true }).click();
    await dialog.getByLabel('Nombre', { exact: true }).fill('paquetes');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await left.getByRole('checkbox', { name: 'Seleccionar paquetes', exact: true }).check();
    await left.getByRole('button', { name: 'Cambiar permisos', exact: true }).click();
    await dialog.getByLabel('Permisos en octal', { exact: true }).fill('700');
    await expect(dialog.getByText('rwx------', { exact: true })).toBeVisible();
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await left.getByRole('checkbox', { name: 'Seleccionar paquetes', exact: true }).check();
    await left.getByRole('button', { name: 'Borrar', exact: true }).click();
    await expect(dialog).toContainText('paquetes');
    await dialog.getByRole('button', { name: 'Borrar', exact: true }).click();
    await expect(left.getByRole('button', { name: 'paquetes', exact: true })).toHaveCount(0);
    await left.getByRole('button', { name: 'Añadir favorito', exact: true }).click();
    await dialog.getByLabel('Nombre', { exact: true }).fill('Trabajo');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(left.getByRole('button', { name: 'Trabajo', exact: true })).toBeVisible();
    await left.getByRole('checkbox', { name: 'Seleccionar config.json', exact: true }).check();
    await left.getByRole('checkbox', { name: 'Seleccionar app.tar.gz', exact: true }).check();
    await page.getByRole('button', { name: 'Subir', exact: true }).click();
    dialog = page.getByRole('dialog', { name: 'El archivo ya existe' });
    await expect(dialog).toBeVisible();
    await shot(page, 'sftp-conflict-dark');
    await dialog.getByRole('combobox').selectOption('overwrite');
    await dialog.getByRole('checkbox').check();
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
    const row = page.locator('.transfer-queue tbody tr').filter({ hasText: 'app.tar.gz' });
    await expect(row.getByText('En curso', { exact: true })).toBeVisible();
    await row.getByRole('button', { name: 'Pausar', exact: true }).click();
    await expect(row.getByText('Pausado', { exact: true })).toBeVisible();
    await shot(page, 'sftp-queue-dark');
    await row.getByRole('button', { name: 'Reanudar', exact: true }).click();
    await page.getByRole('button', { name: 'Pausar todo', exact: true }).click();
    await expect(row.getByText('Pausado', { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Reanudar todo', exact: true }).click();
    await row.getByRole('button', { name: 'Cancelar', exact: true }).click();
    await expect(row.getByText('Cancelado', { exact: true })).toBeVisible();
    await page.getByRole('tab', { name: 'Historial', exact: true }).click();
    await expect(page.locator('.transfer-queue tbody tr')).toHaveCount(2);
    await left.getByRole('combobox', { name: 'Panel izquierdo', exact: true }).selectOption('web-02');
    await expect(page.locator('.sftp-options')).toContainText('los datos pasan por este equipo');
    await expect(right.getByRole('combobox', { name: 'Panel derecho', exact: true })).toHaveValue('web-01');
});
test('SFTP: dragging between panes queues copies and breadcrumbs navigate back and up', async ({ page }) => {
    await open(page, 'sftp');
    const left = page.getByRole('region', { name: 'Panel izquierdo' }), right = page.getByRole('region', { name: 'Panel derecho' });
    await left.getByRole('row').filter({ has: page.getByRole('button', { name: 'README.md', exact: true }) }).dragTo(right);
    await expect(page.locator('.transfer-queue tbody tr')).toContainText('README.md');
    await left.getByRole('button', { name: 'assets', exact: true }).click();
    await expect(left.getByRole('textbox', { name: 'Ruta', exact: true })).toHaveValue('/home/operador/proyecto/assets');
    await left.getByRole('button', { name: 'Volver', exact: true }).click();
    await expect(left.getByRole('textbox', { name: 'Ruta', exact: true })).toHaveValue('/home/operador/proyecto');
    await left.getByRole('button', { name: 'Adelante', exact: true }).click();
    await left.getByRole('button', { name: 'Subir un nivel', exact: true }).click();
    await expect(left.getByRole('textbox', { name: 'Ruta', exact: true })).toHaveValue('/home/operador/proyecto');
});
test('monitoring: dashboard, observed gaps, ranges, actions, group filter and light theme', async ({ page }) => {
    await open(page, 'monitoring');
    await expect(page.locator('.monitor-list tbody tr')).toHaveCount(7);
    await expect(page.locator('.bar-unknown').first()).toBeVisible();
    await expect(page.locator('.monitor-detail canvas')).toBeVisible();
    await shot(page, 'monitoring-dark');
    await page.getByRole('combobox', { name: 'Periodo de la gráfica', exact: true }).selectOption('365');
    await page.getByRole('button', { name: 'Comprobar ahora', exact: true }).click();
    await expect(page.locator('.monitor-detail .metric-number')).toContainText('42');
    await page.getByRole('button', { name: 'Pausar', exact: true }).click();
    await expect(page.locator('.monitor-detail').getByText('Pausado', { exact: true }).first()).toBeVisible();
    await page.getByRole('button', { name: 'Reanudar', exact: true }).click();
    await page.getByRole('button', { name: 'Mantenimiento', exact: true }).click();
    await page.getByRole('dialog').getByRole('spinbutton').fill('30');
    await page.getByRole('dialog').getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.locator('.context-sidebar').getByRole('button', { name: /^Pruebas/ }).click();
    await expect(page.locator('.monitor-list tbody tr')).toHaveCount(2);
    await page.locator('.context-sidebar').getByRole('button', { name: /^Todos/ }).click();
    await light(page, 'Monitoreo');
    await expect(page.locator('.monitor-detail canvas')).toBeVisible();
    await shot(page, 'monitoring-light');
});
test('monitor form: every check kind, Probar, write-only secret and channel manager', async ({ page }) => {
    await open(page, 'monitoring');
    await page.getByRole('button', { name: 'Nuevo monitor', exact: true }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Nombre', { exact: true }).fill('Disponibilidad de pruebas');
    for (const kind of ['ping', 'tcp', 'http', 'dns', 'tls', 'ssh_command', 'udp', 'snmp', 'database']) {
        await dialog.getByLabel('Tipo', { exact: true }).selectOption(kind);
        if (kind === 'ssh_command')
            await dialog.getByLabel('Host SSH', { exact: true }).selectOption('web-01');
        if (kind === 'database')
            await dialog.getByLabel('Motor de base de datos', { exact: true }).selectOption('postgres');
        await dialog.getByRole('button', { name: 'Probar', exact: true }).click();
        await expect(dialog.getByRole('status')).toContainText('Comprobación ficticia correcta');
    }
    await dialog.getByLabel('Tipo', { exact: true }).selectOption('snmp');
    await dialog.getByLabel('Comunidad SNMP v2c (secreta)', { exact: true }).fill('ficticia-escritura');
    await dialog.getByRole('button', { name: 'Probar', exact: true }).click();
    await shot(page, 'monitor-form-test');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(page.locator('.monitor-list tbody tr')).toHaveCount(8);
    await page.getByRole('button', { name: /Disponibilidad de pruebas/ }).click();
    await page.locator('.monitor-detail').getByRole('button', { name: 'Editar', exact: true }).click();
    await expect(dialog).toContainText('Secreto guardado');
    await expect(dialog.getByLabel('Comunidad SNMP v2c (secreta)', { exact: true })).toBeEmpty();
    await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
    await page.getByRole('button', { name: 'Canales de alerta', exact: true }).click();
    await dialog.getByRole('button', { name: 'Nuevo canal', exact: true }).click();
    await dialog.getByLabel('Nombre', { exact: true }).fill('Webhook de pruebas');
    await dialog.getByLabel('Tipo', { exact: true }).selectOption('webhook');
    await dialog.getByLabel('URL del webhook (secreta)', { exact: true }).fill('https://alerts.example.com/kiitos');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    const row = dialog.locator('.entity-row').filter({ hasText: 'Webhook de pruebas' });
    await row.getByRole('button', { name: 'Probar', exact: true }).click();
    await expect(page.getByRole('status').filter({ hasText: 'Notificación de prueba enviada' })).toBeVisible();
    await dialog.getByRole('button', { name: 'Cerrar', exact: true }).last().click();
});
test('Zabbix: all severities, filtering, secondary acknowledge, hosts, graph ranges and light theme', async ({ page }) => {
    await open(page, 'zabbix');
    await expect(page.locator('.zabbix-problems tbody tr')).toHaveCount(6);
    await expect(page.locator('.zabbix-metrics canvas')).toBeVisible();
    await shot(page, 'zabbix-dark');
    const acknowledge = page.getByRole('button', { name: 'Reconocer', exact: true }).first();
    await expect(acknowledge).not.toHaveClass(/p-button-primary/);
    await acknowledge.click();
    const dialog = page.getByRole('dialog');
    await dialog.getByLabel('Mensaje (opcional)', { exact: true }).fill('Revisando capacidad; datos ficticios.');
    await shot(page, 'zabbix-acknowledge');
    await dialog.getByRole('button', { name: 'Reconocer', exact: true }).click();
    await expect(page.getByText('✓ Reconocido', { exact: true })).toBeVisible();
    await page.locator('.zabbix-filters').getByRole('combobox', { name: 'Severidad', exact: true }).selectOption('5');
    await expect(page.locator('.zabbix-problems tbody tr')).toHaveCount(1);
    await page.locator('.zabbix-filters').getByRole('combobox', { name: 'Severidad', exact: true }).selectOption('');
    await page.getByRole('textbox', { name: 'Filtrar por host…', exact: true }).fill('web-02');
    await expect(page.locator('.zabbix-problems tbody tr')).toHaveCount(4);
    await page.getByRole('textbox', { name: 'Filtrar por host…', exact: true }).fill('');
    for (const range of ['6 h', '24 h', '7 d', '30 d']) {
        await page.getByRole('button', { name: range, exact: true }).click();
        await expect(page.locator('.zabbix-metrics canvas')).toBeVisible();
    }
    await page.locator('.zabbix-view').getByRole('tab', { name: 'Hosts', exact: true }).click();
    await expect(page.locator('.zabbix-hosts tbody tr')).toHaveCount(2);
    await page.getByRole('button', { name: 'Vincular automáticamente', exact: true }).click();
    await page.getByRole('tab', { name: /^Problemas/ }).click();
    await light(page, 'Zabbix');
    await expect(page.locator('.zabbix-metrics canvas')).toBeVisible();
    await shot(page, 'zabbix-light');
});
test('Zabbix server validation, saved token is blank when editing and manual host linking', async ({ page }) => {
    await open(page, 'zabbix');
    await page.getByRole('button', { name: 'Nuevo servidor Zabbix', exact: true }).click();
    let dialog = page.getByRole('dialog');
    await dialog.getByLabel('Nombre', { exact: true }).fill('Zabbix Pruebas');
    await dialog.getByLabel('URL de Zabbix', { exact: true }).fill('https://zabbix-test.example.com');
    await dialog.getByLabel('Token de API', { exact: true }).fill('token-ficticio');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await page.getByRole('button', { name: 'Servidores', exact: true }).click();
    await dialog.locator('.entity-row').filter({ hasText: 'Zabbix Pruebas' }).getByRole('button', { name: 'Editar', exact: true }).click();
    await expect(dialog.getByLabel('Token de API', { exact: true })).toBeEmpty();
    await expect(dialog).toContainText('Secreto guardado');
    await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
    await page.getByRole('button', { name: 'Hosts', exact: true }).first().click();
    await page.locator('.host-detail').getByRole('button', { name: 'Vincular a Zabbix', exact: true }).click();
    dialog = page.getByRole('dialog');
    await dialog.getByLabel('Servidor', { exact: true }).selectOption('zabbix-b');
    await dialog.getByLabel('Host', { exact: true }).selectOption('102');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(page.locator('.host-zabbix')).toContainText('Poco espacio en disco');
});
test('automations: editor, cron errors recover, variables, ordered steps, simulate, confirm, live output and missed history', async ({ page }) => {
    await open(page, 'automations');
    await expect(page.getByRole('textbox', { name: 'Nombre', exact: true })).toHaveValue('Desplegar web');
    await expect(page.locator('.automation-step')).toHaveCount(3);
    await expect(page.locator('.cron-preview')).toContainText('Próximas 3 ejecuciones');
    await page.getByRole('textbox', { name: 'Cron (5 campos, opcional)', exact: true }).fill('invalid');
    await expect(page.getByRole('alert')).toContainText('El horario no es válido');
    await expect(page.locator('.cron-preview')).toHaveCount(0);
    await page.getByRole('textbox', { name: 'Cron (5 campos, opcional)', exact: true }).fill('0 2 * * *');
    await expect(page.locator('.cron-preview')).toBeVisible();
    await page.getByRole('textbox',{name:'Nombre',exact:true}).fill('Desplegar web QA');
    await page.getByRole('button', { name: 'Subir paso 3', exact: true }).click();
    await expect(page.getByRole('button',{name:'Ejecutar',exact:true})).toBeDisabled();
    await expect(page.getByText('Cambios guardados',{exact:true})).toHaveCount(0);
    await expect(page.locator('.automation-step').nth(1).getByRole('combobox').first()).toHaveValue('condition');
    await page.getByRole('button', { name: 'Bajar paso 2', exact: true }).click();
    await page.getByRole('button', { name: 'Simular', exact: true }).click();
    let dialog = page.getByRole('dialog', { name: 'Simulación', exact: true });
    await expect(dialog).toContainText('web-01');
    await expect(dialog).toContainText('web-02');
    await expect(dialog).toContainText('systemctl is-active nginx');
    await shot(page, 'automation-simulate');
    await dialog.getByRole('button', { name: 'Cerrar', exact: true }).last().click();
    await expect(page.getByRole('button',{name:'Ejecutar',exact:true})).toBeDisabled();
    await expect(page.getByText('Cambios guardados',{exact:true})).toHaveCount(0);
    await page.getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Ejecutar', exact: true })).toBeEnabled();
    await shot(page, 'automation-editor-dark');
    await page.getByRole('button', { name: 'Ejecutar', exact: true }).click();
    dialog = page.getByRole('dialog');
    await dialog.getByRole('textbox', { name: 'servicio', exact: true }).fill('nginx');
    await dialog.getByRole('button', { name: 'Continuar', exact: true }).click();
    await expect(dialog).toContainText('Destinos finales (2)');
    await expect(dialog).toContainText('systemctl is-active nginx');
    await dialog.getByRole('button', { name: 'Ejecutar', exact: true }).click();
    await expect(page.locator('.run-host')).toHaveCount(2);
    await expect(page.locator('.run-host').first()).toContainText('nginx activo');
    await shot(page, 'automation-run-dark');
    await expect(page.locator('.run-view>.section-heading')).toContainText('Completado');
    await page.getByRole('tab', { name: 'Historial', exact: true }).click();
    await expect(page.locator('.automations-view tbody')).toContainText('Perdida');
});
test('snippets manager and insertion use variables and the focused broadcast pane', async ({ page }) => {
    await open(page, 'automations');
    await page.getByRole('button', { name: 'Snippets', exact: true }).click();
    let dialog = page.getByRole('dialog');
    await dialog.getByRole('button', { name: 'Nuevo snippet', exact: true }).click();
    await dialog.getByLabel('Nombre', { exact: true }).fill('Mensaje de operación');
    await dialog.getByLabel('Script', { exact: true }).fill('echo {{mensaje}}');
    await dialog.getByRole('button', { name: 'Añadir variable', exact: true }).click();
    await dialog.getByLabel('Nombre de variable', { exact: true }).fill('mensaje');
    await dialog.getByLabel('Valor por defecto', { exact: true }).fill('hola');
    await dialog.getByRole('button', { name: 'Guardar', exact: true }).click();
    await expect(dialog).toContainText('Mensaje de operación');
    await dialog.getByRole('button', { name: 'Cerrar', exact: true }).last().click();
    await page.getByRole('button', { name: 'Terminal local', exact: true }).click();
    await expect(page.locator('.terminal-state')).toHaveCount(0);
    await page.getByRole('button', { name: 'Dividir vertical', exact: true }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Dividir', exact: true }).click();
    await expect(page.locator('.terminal-state')).toHaveCount(0);
    await page.getByRole('button', { name: 'Broadcast', exact: true }).click();
    await page.locator('.xterm-helper-textarea').last().focus();
    await page.getByRole('button', { name: 'Snippets', exact: true }).click();
    dialog = page.getByRole('dialog');
    await dialog.getByRole('button', { name: 'Mensaje de operación', exact: true }).click();
    await dialog.getByRole('textbox', { name: 'mensaje', exact: true }).fill('validación');
    await dialog.getByRole('button', { name: 'Resolver variables', exact: true }).click();
    await expect(dialog.locator('pre')).toHaveText('echo validación');
    await expect(dialog).toContainText('Broadcast activo');
    await shot(page, 'terminal-snippet');
    await dialog.getByRole('button', { name: 'Insertar en terminal', exact: true }).click();
    await expect(page.locator('.terminal-pane').first().locator('.xterm-rows')).toContainText('echo validación');
    await expect(page.locator('.terminal-pane').last().locator('.xterm-rows')).toContainText('echo validación');
});
test('settings updates and all export sections are enabled', async ({ page }) => {
    await open(page, 'settings');
    await page.getByRole('button', { name: 'General', exact: true }).click();
    await page.getByRole('button', { name: 'Buscar actualizaciones', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Actualización disponible' });
    await expect(dialog).toContainText('0.2.0-beta.1');
    await expect(dialog).toContainText('Novedades');
    await shot(page, 'update-dialog');
    await dialog.getByRole('button', { name: 'Instalar y reiniciar', exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await page.locator('.context-sidebar').getByRole('button', { name: 'Importar y exportar', exact: true }).click();
    for (const section of ['Monitores', 'Snippets', 'Automatizaciones', 'Servidores Zabbix'])
        await expect(page.locator('.export-panel').getByRole('checkbox', { name: section, exact: true })).toBeChecked();
});
test('early terminal exits stay ended, and locking pauses polling without error toasts', async ({ page }) => {
    await open(page, 'hosts', 'early-exit');
    await page.getByRole('button', { name: 'Terminal local', exact: true }).click();
    await expect(page.getByText('Sesión terminada (código 0)', { exact: true })).toBeVisible();
    await expect(page.locator('.status-bar')).toContainText('0 sesiones');
    await page.getByRole('button', { name: 'Bloquear bóveda', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Desbloquea tu bóveda' })).toBeVisible();
    await page.clock.install();
    await page.clock.fastForward(15000);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(page.locator('.app-shell')).toBeHidden();
});
test('all new workspaces fit narrower desktop windows with no errors or external requests', async ({ page }) => {
    const errors: string[] = [], requests: string[] = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => { if (m.type() === 'error')
        errors.push(m.text()); });
    page.on('requestfailed', r => requests.push(r.url()));
    page.on('response', r => { if (r.status() >= 400)
        requests.push(`${r.status()} ${r.url()}`); });
    page.on('request', r => { if (new URL(r.url()).host !== new URL(test.info().project.use.baseURL!).host)
        requests.push(r.url()); });
    await open(page, 'sftp');
    for (const module of ['SFTP', 'Monitoreo', 'Zabbix', 'Automatizaciones']) {
        await page.getByRole('button', { name: module, exact: true }).first().click();
        if (module === 'Monitoreo')
            await expect(page.locator('.monitor-detail canvas')).toBeVisible();
        if (module === 'Zabbix')
            await expect(page.locator('.zabbix-metrics canvas')).toBeVisible();
        await page.setViewportSize({ width: 768, height: 1024 });
        await expect(page.getByRole('button', { name: 'Bloquear bóveda', exact: true })).toBeVisible();
        expect(await page.locator('.tab-panel:visible').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true);
        await shot(page, `narrow-${module.toLowerCase()}`);
        await page.setViewportSize({ width: 1440, height: 900 });
    }
    expect(errors).toEqual([]);
    expect(requests).toEqual([]);
});
test('closing a picked-key import discards its backend token on cancel and Escape', async ({ page }) => {
    await open(page, 'keys');
    await page.evaluate(async () => { const source = '/src/api/index.ts'; const { keys } = await import(source); const original = keys.forgetFile; Object.assign(window, { __discardedKeyTokens: [] as string[] }); keys.forgetFile = async (token: string) => { (window as unknown as {
        __discardedKeyTokens: string[];
    }).__discardedKeyTokens.push(token); return original(token); }; });
    for (const close of ['cancel', 'escape']) {
        await page.getByRole('button', { name: 'Importar', exact: true }).click();
        const dialog = page.getByRole('dialog');
        await dialog.getByRole('button', { name: 'Elegir archivo', exact: true }).click();
        await expect(dialog.getByLabel('Nombre', { exact: true })).toHaveValue('id_ed25519');
        if (close === 'cancel')
            await dialog.getByRole('button', { name: 'Cancelar', exact: true }).click();
        else
            await page.keyboard.press('Escape');
        await expect(dialog).toHaveCount(0);
    }
    const result = await page.evaluate(async () => { const tokens = (window as unknown as {
        __discardedKeyTokens: string[];
    }).__discardedKeyTokens; const source = '/src/api/index.ts'; const { keys } = await import(source); const forgotten = await Promise.all(tokens.map(async (token) => { try {
        await keys.inspect('', null, token);
        return false;
    }
    catch (e) {
        return (e as {
            code: string;
        }).code === 'not_found';
    } })); return { count: tokens.length, forgotten }; });
    expect(result).toEqual({ count: 2, forgotten: [true, true] });
});
