import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createApp, nextTick, type App, type Component } from 'vue';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { installMock } from '../src/mock/backend';
import { useWorkspace } from '../src/stores/workspace';
import { i18n } from '../src/i18n';
import { app as apiApp, snippets, sftp } from '../src/api';
import TerminalSnippets from '../src/components/TerminalSnippets.vue';
import SftpPane from '../src/components/SftpPane.vue';

vi.mock('../src/components/Modal.vue', () => ({ default: { template: '<section role="dialog"><slot /><slot name="footer" /></section>' } }));
vi.mock('../src/components/UiButton.vue', () => ({ default: { props: ['label', 'loading'], template: '<button :disabled="$attrs.disabled || loading" :data-loading="!!loading"><slot>{{ label }}</slot></button>' } }));

let pinia: ReturnType<typeof createPinia>;
let mounted: App | undefined;
let root: HTMLDivElement;
beforeEach(async () => {
    vi.useFakeTimers();
    sessionStorage.clear();
    window.history.replaceState({}, '', '/?scenario=workspace');
    vi.stubGlobal('matchMedia', vi.fn(() => ({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() })));
    pinia = createPinia();
    setActivePinia(pinia);
    await installMock();
    await useWorkspace().initialize();
    root = document.createElement('div');
    document.body.append(root);
});
afterEach(() => {
    mounted?.unmount();
    mounted = undefined;
    root.remove();
    vi.restoreAllMocks();
    vi.clearAllTimers();
    vi.useRealTimers();
    clearMocks();
    vi.unstubAllGlobals();
});
async function flush() { await vi.advanceTimersByTimeAsync(0); await nextTick(); }
async function mount(component: Component, props: Record<string, unknown>) {
    mounted = createApp(component, props).use(pinia).use(i18n);
    const instance = mounted.mount(root);
    await flush();
    return instance;
}
function button(text: string) {
    const found = [...root.querySelectorAll('button')].find(b => b.textContent?.trim() === text);
    expect(found, text).toBeTruthy();
    return found!;
}
async function click(text: string) { button(text).click(); await flush(); }
function deferred<T>() {
    let resolve!: (value: T) => void, reject!: (reason: unknown) => void;
    const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
    return { promise, resolve, reject };
}
async function picker() {
    await mount(TerminalSnippets, { targetName: 'Local', disabled: false, broadcast: false });
    await click('Snippets');
}

describe('snippet rendering generations', () => {
    it.each([true, false])('keeps the latest preview and busy state when older work finishes first: %s', async olderFirst => {
        const older = deferred<string>(), latest = deferred<string>();
        vi.spyOn(snippets, 'render').mockReturnValueOnce(older.promise).mockReturnValueOnce(latest.promise);
        await picker();
        await click('Estado de servicio');
        await click('Uso de disco');
        expect(button('Insertar en terminal').disabled).toBe(true);
        if (olderFirst) {
            older.resolve('obsolete'); await flush();
            expect(button('Insertar en terminal').disabled).toBe(true);
            expect(root.querySelector('pre')).toBeNull();
        }
        latest.resolve('df -h'); await flush();
        expect(root.querySelector('pre')?.textContent).toBe('df -h');
        expect(button('Insertar en terminal').disabled).toBe(false);
        if (!olderFirst) { older.resolve('obsolete'); await flush(); }
        expect(root.querySelector('pre')?.textContent).toBe('df -h');
    });
    it('invalidates pending work on variable input and allows a new render immediately', async () => {
        const older = deferred<string>(), latest = deferred<string>();
        const render = vi.spyOn(snippets, 'render').mockReturnValueOnce(older.promise).mockReturnValueOnce(latest.promise);
        await picker(); await click('Estado de servicio');
        expect(button('Resolver variables').dataset.loading).toBe('true');
        const input = root.querySelector('input')!;
        input.value = 'postgres'; input.dispatchEvent(new Event('input', { bubbles: true })); await flush();
        expect(button('Resolver variables').dataset.loading).toBe('false');
        older.resolve('systemctl status nginx'); await flush();
        expect(root.querySelector('pre')).toBeNull();
        expect(button('Insertar en terminal').disabled).toBe(true);
        root.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); await flush();
        expect(render).toHaveBeenLastCalledWith('systemctl status {{servicio}}', { servicio: 'postgres' });
        latest.resolve('systemctl status postgres'); await flush();
        expect(root.querySelector('pre')?.textContent).toBe('systemctl status postgres');
        expect(button('Insertar en terminal').disabled).toBe(false);
    });
    it('ignores stale errors and requests that settle after closing the picker', async () => {
        const older = deferred<string>(), latest = deferred<string>();
        vi.spyOn(snippets, 'render').mockReturnValueOnce(older.promise).mockReturnValueOnce(latest.promise);
        await picker(); await click('Estado de servicio'); await click('Uso de disco');
        older.reject(new Error('obsolete failure')); await flush();
        expect(useWorkspace().notices).toEqual([]);
        await click('Cancelar'); latest.resolve('df -h'); await flush();
        await click('Snippets');
        expect(root.querySelector('pre')).toBeNull();
        expect(button('Insertar en terminal').disabled).toBe(true);
    });
});

describe('absolute SFTP paths and cached operating system', () => {
    it.each(['local', 'web-01'])('rejects relative input without listing or changing %s navigation', async endpoint => {
        const instance = await mount(SftpPane, { initial: endpoint, label: 'Pane', hidden: false }) as unknown as { path: string };
        const home = endpoint === 'local' ? '/home/operador/proyecto' : '/var/www/app';
        expect(instance.path).toBe(home);
        const list = vi.spyOn(sftp, 'list'), info = vi.spyOn(apiApp, 'info');
        const input = root.querySelector<HTMLInputElement>('input.mono')!;
        input.value = 'assets'; input.dispatchEvent(new Event('input', { bubbles: true }));
        root.querySelector('form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); await flush();
        expect(list).not.toHaveBeenCalled();
        expect(instance.path).toBe(home);
        expect(input.value).toBe(home);
        expect(useWorkspace().notices.at(-1)?.text).toBe('Escribe una ruta absoluta para abrir una carpeta.');
        await click('assets');
        expect(list).toHaveBeenLastCalledWith(endpoint, home + '/assets');
        expect(instance.path).toBe(home + '/assets');
        expect(info).not.toHaveBeenCalled();
    });
    it.each(['windows', 'unc'])('caches the mock %s operating system and preserves native roots', async style => {
        window.history.replaceState({}, '', `/?scenario=workspace&localPaths=${style}`);
        await installMock(); await useWorkspace().initialize();
        expect(useWorkspace().info?.os).toBe('windows');
        const instance = await mount(SftpPane, { initial: 'local', label: 'Pane', hidden: false }) as unknown as { path: string };
        const home = style === 'windows' ? String.raw`C:\Users\operador\proyecto` : String.raw`\\files.example.com\share\proyecto`;
        expect(instance.path).toBe(home);
        await click('assets');
        expect(instance.path).toBe(home + '\\assets');
    });
});
