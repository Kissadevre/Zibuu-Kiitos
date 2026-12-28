import { expect, type Page } from '@playwright/test';

/** Measure painted text, compositing translucent backgrounds through ancestors. */
export async function visualViolations(page: Page) {
    return page.evaluate(() => {
        type RGB = [number, number, number, number];
        // A page repeats a few colours thousands of times.
        const parsed = new Map<string, RGB>();
        const parse = (value: string): RGB => {
            const known = parsed.get(value);
            if (known) return known;
            const canvas = document.createElement('canvas');
            canvas.width = canvas.height = 1;
            const context = canvas.getContext('2d')!;
            context.fillStyle = value;
            context.fillRect(0, 0, 1, 1);
            const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
            const color: RGB = [r!, g!, b!, a! / 255];
            parsed.set(value, color);
            return color;
        };
        const over = (a: RGB, b: RGB): RGB => [
            a[0] * a[3] + b[0] * (1 - a[3]), a[1] * a[3] + b[1] * (1 - a[3]),
            a[2] * a[3] + b[2] * (1 - a[3]), 1,
        ];
        const luminance = (rgb: RGB) => rgb.slice(0, 3).map(x => x / 255).map(x => x <= .04045 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4)
            .reduce((sum, x, i) => sum + x * [.2126, .7152, .0722][i]!, 0);
        const contrast = (a: RGB, b: RGB) => (Math.max(luminance(a), luminance(b)) + .05) / (Math.min(luminance(a), luminance(b)) + .05);
        const visible = (el: Element) => {
            const rect = el.getBoundingClientRect();
            return rect.width > 0 && rect.height > 0 && getComputedStyle(el).visibility !== 'hidden' &&
                !el.closest('[hidden], [inert], .sr-only') && !el.closest('button:disabled, input:disabled, select:disabled, textarea:disabled');
        };
        const background = (el: Element): RGB => {
            const chain: Element[] = [];
            for (let parent: Element | null = el; parent; parent = parent.parentElement) chain.unshift(parent);
            return chain.reduce((paint, node) => over(parse(getComputedStyle(node).backgroundColor), paint), parse(getComputedStyle(document.documentElement).getPropertyValue('--body')));
        };
        const stateErrors: string[] = [], contrastErrors: string[] = [], targetErrors: string[] = [], typeErrors: string[] = [], buttonErrors: string[] = [];
        for (const el of document.querySelectorAll('*')) {
            if (!visible(el) || el.closest('.xterm, .cm-editor, canvas, option, script, style')) continue;
            // SVG icons are not text. ECharts SVG labels use fill rather than color.
            const ownText = [...el.childNodes].some(node => node.nodeType === Node.TEXT_NODE && node.textContent?.trim());
            const control = el.matches('input:not([type=checkbox]):not([type=radio]):not([type=range]), textarea, select');
            if (ownText || control) {
                const css = getComputedStyle(el), bg = background(el);
                const fg = parse(el.matches('svg text, svg tspan') ? css.fill : css.color);
                const score = contrast(over(fg, bg), bg);
                const label = `${el.tagName}.${el.getAttribute('class') || ''}: ${(el.textContent || (el as HTMLInputElement).value || '').trim().slice(0, 60)}`;
                if (score < 4.5) contrastErrors.push(`${label} (${score.toFixed(2)}:1; ${css.color})`);
                if (!['11px', '12px', '13px', '14px', '16px', '18px', '24px', '32px'].includes(css.fontSize)) typeErrors.push(`${label} (${css.fontSize})`);
            }
            if (el.matches('button') && el.querySelector('svg') && !el.textContent?.trim()) {
                const box = el.getBoundingClientRect();
                if (box.width < 24 || box.height < 24) targetErrors.push(`${el.getAttribute('aria-label') || el.className}: ${box.width}x${box.height}`);
            }
            if (el.matches('.p-button')) {
                const box = el.getBoundingClientRect(), css = getComputedStyle(el);
                if (css.fontSize !== '13px' || !([32, 36].some(size => Math.abs(box.height - size) <= 1 / 64))) buttonErrors.push(`${el.textContent}: ${css.fontSize}, ${box.height}px`);
            }
        }
        const tokens = getComputedStyle(document.documentElement);
        const dark = document.documentElement.classList.contains('dark');
        for (const [name, expected] of Object.entries({ danger: dark ? 'rgb(239, 68, 68)' : 'rgb(220, 38, 38)', warning: dark ? 'rgb(245, 158, 11)' : 'rgb(180, 83, 9)', success: dark ? 'rgb(34, 197, 94)' : 'rgb(22, 163, 74)' })) {
            const actual = parse(tokens.getPropertyValue(`--${name}`));
            if (actual.slice(0, 3).join(',') !== parse(expected).slice(0, 3).join(',')) stateErrors.push(`${name} no longer uses its saturated state colour`);
        }
        const red = parse(tokens.getPropertyValue('--danger-ink')).slice(0, 3), delta = Math.max(...red) - Math.min(...red);
        const hue = ((red[1]! - red[2]!) / delta * 60 + 360) % 360;
        if (Math.max(...red) !== red[0] || Math.min(hue, 360 - hue) > 8) stateErrors.push('Danger text must stay red, never brand pink');
        for (const bar of document.querySelectorAll('.bar-down')) {
            if (parse(getComputedStyle(bar).backgroundColor).slice(0, 3).join(',') !== parse(tokens.getPropertyValue('--danger')).slice(0, 3).join(',')) stateErrors.push('Down uptime bar lost its saturated red');
        }
        for (const icon of document.querySelectorAll('.check-state > svg, .status-dot.up > svg, svg.success-text, svg.danger-text, svg.warning-text, .favorite.active, .system-critical > svg')) {
            if (!visible(icon)) continue;
            const score = contrast(parse(getComputedStyle(icon).color), background(icon));
            if (score < 3) stateErrors.push(`${icon.getAttribute('class')}: icon contrast ${score.toFixed(2)}`);
        }
        return { stateErrors, contrastErrors, targetErrors, typeErrors, buttonErrors };
    });
}

export async function assertVisualSystem(page: Page, module: string) {
    const result = await visualViolations(page);
    expect.soft(result.stateErrors, `${module} state colours`).toEqual([]);
    expect.soft(result.contrastErrors, `${module} text contrast`).toEqual([]);
    expect.soft(result.targetErrors, `${module} icon targets`).toEqual([]);
    expect.soft(result.typeErrors, `${module} type scale`).toEqual([]);
    expect.soft(result.buttonErrors, `${module} button sizes`).toEqual([]);
    await expect(page.locator('.workspace-content h1 svg, .workspace-content h1 .zabbix-icon')).toHaveCount(0);
    const title = await page.locator('.workspace-content h1').first().boundingBox();
    const content = await page.locator('.workspace-content').boundingBox();
    expect.soft(title!.x - content!.x, `${module} title left inset`).toBe(24);
    expect.soft(title!.y - content!.y, `${module} title top inset`).toBe(24);
}
