import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { clearMocks } from '@tauri-apps/api/mocks';
import { app } from '../src/api';
import { installMock } from '../src/mock/backend';
import { applyLanguage } from '../src/utils/language';
import { i18n, setLanguage } from '../src/i18n';
import { useWorkspace } from '../src/stores/workspace';

beforeEach(async () => {
  sessionStorage.clear(); window.history.replaceState({}, '', '/?scenario=workspace');
  vi.stubGlobal('matchMedia', vi.fn(() => ({ matches:false })));
  setActivePinia(createPinia()); await installMock();
});
afterEach(async () => { vi.restoreAllMocks(); vi.unstubAllGlobals(); clearMocks(); await setLanguage('es'); });
describe('applying a language', () => {
  it('falls back to Spanish on a system-locale failure', async () => {
    await setLanguage('en'); vi.spyOn(app, 'systemLocale').mockRejectedValueOnce(new Error('unavailable'));
    await applyLanguage('system'); expect(i18n.global.locale.value).toBe('es');
  });
  it('ignores a late system-locale result from an older preview', async () => {
    let release!: (locale:string) => void;
    vi.spyOn(app, 'systemLocale').mockImplementationOnce(() => new Promise(resolve => {release = resolve;})).mockResolvedValue('en-US');
    const previous = applyLanguage('es'); await applyLanguage('en'); release('es-MX'); await previous;
    expect(i18n.global.locale.value).toBe('en');
  });
  it('applies saved and reloaded settings while retaining open tab identity and unsaved editor state', async () => {
    const s = useWorkspace(); await s.initialize(); s.connect(null); s.go('zabbix'); s.openEditor('local', '/tmp/config.json');
    const editor = s.activeTab!; editor.dirty = true;
    const tabs = s.tabs.map(tab => tab.id);
    await s.saveSettings({...s.settings!, language:'en'});
    expect(s.tabs.map(tab => tab.id)).toEqual(tabs);
    expect(s.tabs.find(tab => tab.kind === 'terminal')!.title).toBe('Local terminal');
    expect(s.activeTab).toBe(editor); expect(editor.dirty).toBe(true);
    await app.saveSettings({...s.settings!, language:'es'}); await s.loadSettings();
    expect(i18n.global.locale.value).toBe('es'); expect(s.tabs.find(tab => tab.kind === 'terminal')!.title).toBe('Terminal local');
  });
});
