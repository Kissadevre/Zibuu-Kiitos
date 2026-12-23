import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';

const sizes = [11, 12, 13, 14, 16, 18, 24, 32];
const walk = (dir: string): string[] => readdirSync(dir, { withFileTypes: true }).flatMap(entry =>
    entry.isDirectory() ? walk(resolve(dir, entry.name)) : [resolve(dir, entry.name)]);

// Scan declarations, including font shorthand and inline Vue styles, so a raw size
// cannot bypass the guard simply by moving out of the shared stylesheet.
function violations(source: string) {
    const errors: string[] = [];
    const css = source.replace(/\/\*[\s\S]*?\*\//g, '');
    for (const [, property, value] of css.matchAll(/(?:^|[;{\s"'])(font-size|font|(?:padding|margin)(?:-(?:top|right|bottom|left|inline(?:-start|-end)?|block(?:-start|-end)?))?|(?:row-|column-)?gap)\s*:\s*([^;}"']+)/g)) {
        const text = value!.trim();
        if (property === 'font-size' && !/^var\(--text-(11|12|13|14|16|18|24|32)\)$/.test(text)) errors.push(`${property}: ${text}`);
        if (property === 'font' && /\d(?:px|rem|em|pt|%)/.test(text)) errors.push(`${property}: ${text}`);
        if (property !== 'font' && property !== 'font-size') {
            for (const length of text.matchAll(/(-?\d*\.?\d+)(px|rem|em|pt)\b/g)) {
                const n = Math.abs(Number(length[1]));
                if (length[2] !== 'px' || (n >= 4 && n % 4 !== 0)) errors.push(`${property}: ${text}`);
            }
            for (const token of text.matchAll(/var\((--[^,)]+)/g)) {
                if (!/^--space-\d+$/.test(token[1]!)) errors.push(`${property}: ${text}`);
            }
        }
    }
    return errors;
}

describe('visual system guard', () => {
    it('uses the approved type scale and 4px spacing tokens', () => {
        const tokens = readFileSync(resolve('src/theme/variables.css'), 'utf8');
        for (const size of sizes) expect(tokens).toMatch(new RegExp(`--text-${size}:\\s*${size}px;`));
        const spaces = [...tokens.matchAll(/--space-(\d+):\s*(\d+)px;/g)];
        expect(spaces.length).toBeGreaterThan(10);
        for (const [, name, value] of spaces) { expect(Number(name)).toBe(Number(value)); expect(Number(value) % 4).toBe(0); }
    });

    it('rejects raw type sizes and off-grid spacing in CSS and Vue styles', () => {
        const files = [resolve('src/style.css'), ...walk(resolve('src')).filter(file => file.endsWith('.vue'))];
        const errors = files.flatMap(file => {
            const source = readFileSync(file, 'utf8');
            const styles = file.endsWith('.css') ? source : [...source.matchAll(/<style\b[^>]*>([\s\S]*?)<\/style>|(?<!:)\bstyle="([^"]*)"/g)].map(match => match[1] || match[2]).join('\n');
            return violations(styles).map(error => `${file}: ${error}`);
        });
        expect(errors).toEqual([]);
        expect(readFileSync(resolve('src/style.css'), 'utf8')).not.toMatch(/font-weight:\s*800/);
    });

    it('keeps saturated state hues distinct from accessible text and brand pink', () => {
        const css = readFileSync(resolve('src/theme/variables.css'), 'utf8');
        const darkStart = css.indexOf(':root.dark {');
        const palettes = [css.slice(0, darkStart), css.slice(darkStart, css.indexOf('}', darkStart))]
            .map(block => Object.fromEntries([...block.matchAll(/--([\w-]+):\s*(#[\da-f]{6});/g)].map(([, name, value]) => [name, value!])));
        const rgb = (hex: string) => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
        const hue = (hex: string) => {
            const [r, g, b] = rgb(hex) as [number, number, number], max = Math.max(r, g, b), delta = max - Math.min(r, g, b);
            return ((max === r ? (g - b) / delta : max === g ? (b - r) / delta + 2 : (r - g) / delta + 4) * 60 + 360) % 360;
        };
        const luminance = (hex: string) => rgb(hex).map(x => x <= .04045 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4)
            .reduce((sum, x, i) => sum + x * [.2126, .7152, .0722][i]!, 0);
        const contrast = (a: string, b: string) => (Math.max(luminance(a), luminance(b)) + .05) / (Math.min(luminance(a), luminance(b)) + .05);
        for (const [i, tokens] of palettes.entries()) {
            expect(tokens.danger).toBe(i ? '#ef4444' : '#dc2626');
            expect(tokens.warning).toBe(i ? '#f59e0b' : '#b45309');
            expect(tokens.success).toBe(i ? '#22c55e' : '#16a34a');
            for (const token of ['danger', 'danger-ink']) {
                const angle = hue(tokens[token]!);
                expect(Math.min(angle, 360 - angle), token).toBeLessThanOrEqual(8);
            }
            for (const ink of ['danger-ink', 'warning-ink', 'success-ink']) {
                for (const surface of ['body', 'surface', 'surface-hover', 'selected', 'danger-bg', 'warning-bg']) {
                    expect(contrast(tokens[ink]!, tokens[surface]!), `${i}: ${ink}/${surface}`).toBeGreaterThanOrEqual(4.5);
                }
            }
            expect(hue(tokens['secondary-ink']!)).toBeGreaterThan(320);
            expect(hue(tokens['secondary-ink']!)).toBeLessThan(350);
            for (const surface of ['body', 'surface', 'surface-hover', 'selected']) expect(contrast(tokens['secondary-ink']!, tokens[surface]!)).toBeGreaterThanOrEqual(3);
        }
        expect(css).not.toMatch(/data-density="compact"[^}]*--control-height/);
        const styles = readFileSync(resolve('src/style.css'), 'utf8');
        expect(styles).toMatch(/\.bar-down\s*\{\s*background:\s*var\(--danger\)/);
    });

    it('detects regressions in shorthand, scoped and inline declarations', () => {
        expect(violations('h1 { font-size: 15px; padding: 6px 12px; gap: 1rem; }')).toHaveLength(3);
        expect(violations('font: 400 14px/1.5 sans-serif; margin-inline: -5px;')).toHaveLength(2);
        expect(violations('h1 { font-size: var(--text-24); padding: var(--space-12) 2px; margin: auto; gap: 0; }')).toEqual([]);
    });
});
