import { afterEach, describe, expect, it, vi } from 'vitest';
import { createApp, h, nextTick, reactive, type App } from 'vue';
import PrimeVue from 'primevue/config';
import UiButton from '../src/components/UiButton.vue';

let app: App | undefined;
let root: HTMLDivElement | undefined;
afterEach(() => { app?.unmount(); root?.remove(); });

function mount(props: { loading?: boolean; disabled?: boolean; iconOnly?: boolean }, customSlot = false) {
    const state = reactive(props), click = vi.fn();
    root = document.createElement('div');
    document.body.append(root);
    app = createApp({ render: () => h(UiButton, { ...state, label: 'Guardar', onClick: click },
        customSlot ? { default: () => h('span', { 'data-testid': 'content' }, 'Guardar') } : undefined) });
    app.use(PrimeVue, { unstyled: true }).mount(root);
    return { state, click, button: root.querySelector('button')! };
}

describe('UiButton native loading state', () => {
    it.each([false, undefined])('blocks clicks with loading and disabled=%s, then returns to normal', async disabled => {
        const { state, click, button } = mount({ loading: true, disabled });
        expect(button.disabled).toBe(true);
        expect(button.getAttribute('aria-busy')).toBe('true');
        expect(button.getAttribute('aria-label')).toBe('Guardar');
        expect(button.textContent).toBe('Guardar');
        expect(button.querySelector('.ui-button-spinner[aria-hidden="true"]')).not.toBeNull();
        button.click();
        expect(click).not.toHaveBeenCalled();
        state.loading = false;
        await nextTick();
        expect(button.disabled).toBe(false);
        expect(button.hasAttribute('aria-busy')).toBe(false);
        expect(button.querySelector('.ui-button-spinner')).toBeNull();
        expect(button.textContent).toBe('Guardar');
        button.click();
        expect(click).toHaveBeenCalledOnce();
        state.disabled = true;
        await nextTick();
        button.click();
        expect(button.disabled).toBe(true);
        expect(click).toHaveBeenCalledOnce();
    });

    it.each([false, true])('keeps custom content except for an icon-only loading button: %s', async iconOnly => {
        const { state, button } = mount({ iconOnly, loading: false }, true);
        expect(button.querySelector('[data-testid="content"]')).not.toBeNull();
        state.loading = true;
        await nextTick();
        expect(button.querySelector('.ui-button-spinner')).not.toBeNull();
        expect(!!button.querySelector('[data-testid="content"]')).toBe(!iconOnly);
        expect(button.getAttribute('aria-label')).toBe('Guardar');
        state.loading = false;
        await nextTick();
        expect(button.querySelector('[data-testid="content"]')).not.toBeNull();
    });

    it.each([false, true])('restores focus lost to disabling without stealing a new focus: %s', async moveFocus => {
        const { state, button } = mount({ loading: false });
        const other = document.createElement('input');
        root!.append(other);
        button.focus();
        state.loading = true;
        await nextTick();
        // jsdom does not reproduce Chrome's blur when a focused button becomes disabled.
        button.blur();
        if (moveFocus) other.focus();
        state.loading = false;
        await nextTick();
        await nextTick();
        expect(document.activeElement).toBe(moveFocus ? other : button);
    });
});
