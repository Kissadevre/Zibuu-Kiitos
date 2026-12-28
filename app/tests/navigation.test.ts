import { describe, expect, it } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { moduleIcons, railModules, searchShortcut, closeShortcut, isCloseShortcut } from '../src/utils/navigation';
import { useNavigation } from '../src/stores/navigation';

describe('navigation', () => {
    it('shares module icons and distinguishes session tabs', () => {
        for (const module of railModules) expect(moduleIcons[module]).toBeTruthy();
        expect(moduleIcons['vnc-desktop']).toBe(moduleIcons.desktops);
        expect(moduleIcons['vnc-mosaic']).not.toBe(moduleIcons.desktops);
        expect(moduleIcons.editor).not.toBe(moduleIcons.hosts);
    });
    it.each([
        ['Mozilla/5.0 (X11; Linux x86_64)', 'Ctrl K'],
        ['Mozilla/5.0 (Windows NT 10.0; Win64; x64)', 'Ctrl K'],
        ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', '⌘ K'],
    ])('shows the shortcut for %s', (agent, shortcut) => expect(searchShortcut(agent)).toBe(shortcut));
    it('uses the platform close shortcut and rejects unrelated modifier combinations', () => {
        expect(closeShortcut('Macintosh')).toBe('⌘ W');
        expect(closeShortcut('Windows NT 10.0')).toBe('Ctrl W / Ctrl Mayús W');
        expect(isCloseShortcut(new KeyboardEvent('keydown', { key: 'w', metaKey: true }), 'Macintosh')).toBe(true);
        expect(isCloseShortcut(new KeyboardEvent('keydown', { key: 'w', ctrlKey: true }), 'Macintosh')).toBe(false);
        for (const agent of ['X11; Linux', 'Windows NT 10.0']) {
            expect(isCloseShortcut(new KeyboardEvent('keydown', { key: 'W', ctrlKey: true, shiftKey: true }), agent)).toBe(true);
            expect(isCloseShortcut(new KeyboardEvent('keydown', { key: 'w', ctrlKey: true, altKey: true }), agent)).toBe(false);
            expect(isCloseShortcut(new KeyboardEvent('keydown', { key: 'w', metaKey: true }), agent)).toBe(false);
        }
    });
    it('keeps navigation scoped to the app instance', () => {
        setActivePinia(createPinia());
        const first = useNavigation();
        first.collapsed = true;
        first.settingsSection = 'terminal';
        expect(useNavigation().settingsSection).toBe('terminal');
        setActivePinia(createPinia());
        expect(useNavigation().settingsSection).toBe('security');
        expect(useNavigation().collapsed).toBe(false);
    });
});
