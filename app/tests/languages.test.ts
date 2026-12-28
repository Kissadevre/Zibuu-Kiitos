import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { FALLBACK, i18n, languages, resolveLanguage, setLanguage } from '../src/i18n';

const root = resolve('src/locales');
const read = (language: string) => Object.fromEntries(readdirSync(resolve(root, language)).map(file => [file, JSON.parse(readFileSync(resolve(root, language, file), 'utf8'))]));
/** Path → what a translation must keep: parameters and plural forms. */
function shape(value: unknown, path = '', out: Record<string, string> = {}) {
    if (typeof value === 'string') {
        expect(value.trim(), path).not.toBe('');
        out[path] = [...new Set(value.match(/\{\w+\}/g) ?? [])].sort().join() + ` ×${value.split(' | ').length}`;
    } else for (const [key, item] of Object.entries(value as object)) shape(item, `${path}/${key}`, out);
    return out;
}
afterEach(() => setLanguage(FALLBACK));

describe('languages', () => {
    it.each(languages.map(l => l.code))('%s has the same texts, parameters and plural forms as the reference', code => {
        expect(shape(read(code))).toEqual(shape(read(FALLBACK)));
    });
    it('lists every folder with its own name', () => {
        expect(languages).toEqual([{ code: 'en', name: 'English' }, { code: 'es', name: 'Español' }]);
    });
    it('follows the system, with English for languages that are not available', () => {
        expect(resolveLanguage('system', 'es-MX')).toBe('es');
        expect(resolveLanguage('system', 'en_US.UTF-8')).toBe('en');
        expect(resolveLanguage('system', 'fr-FR')).toBe('en');
        expect(resolveLanguage('system', null)).toBe('en');
        expect(resolveLanguage('es', 'en-US')).toBe('es');
        expect(resolveLanguage('xx', 'en-US')).toBe('es');
    });
    it('switches at once, and the last request wins', async () => {
        await setLanguage('en');
        expect(i18n.global.t('app.cancel')).toBe('Cancel');
        expect(document.documentElement.lang).toBe('en');
        await Promise.all([setLanguage('en'), setLanguage('es')]);
        expect(i18n.global.t('app.cancel')).toBe('Cancelar');
    });
});

import { computed } from 'vue';
import { formatBytes, formatDate, percent } from '../src/utils/operations';
import { formatPercent } from '../src/utils/docker';
import { compareText, formatNumber, lowerCase } from '../src/utils/locale';
import { primeLocale } from '../src/i18n';
import { closeShortcut } from '../src/utils/navigation';
import { editorPhrases } from '../src/editor/phrases';

describe('live language-dependent UI values', () => {
    it('updates cached computed numbers, dates, percentages, sizes and editor phrases', async () => {
        const values = computed(() => ({ number: formatNumber(12345.67), size: formatBytes(1536), percentage: percent(12.5), docker: formatPercent(125.25), date: formatDate(Date.UTC(2026, 11, 22, 12)), phrase: editorPhrases().Find }));
        await setLanguage('es');
        expect(values.value).toMatchObject({ number: '12.345,67', size: '1,5 KiB', percentage: '12,5 %', docker: '125,3 %', phrase: 'Buscar' });
        const spanishDate = values.value.date;
        await setLanguage('en');
        expect(values.value).toMatchObject({ number: '12,345.67', size: '1.5 KiB', percentage: '12.5%', docker: '125.3%', phrase: 'Find' });
        expect(values.value.date).not.toBe(spanishDate);
    });
    it('keeps PrimeVue placeholders literal and translates aria, dates, filters and empty states', async () => {
        await setLanguage('en');
        expect(primeLocale()).toMatchObject({ contains: 'Contains', emptyMessage: 'No available options', dayNames: ['Sunday','Monday','Tuesday','Wednesday','Thursday','Friday','Saturday'], aria: { close:'Close', pageLabel:'Page {page}' }, searchMessage:'{0} results are available' });
        await setLanguage('es');
        expect(primeLocale()).toMatchObject({ contains:'Contiene', emptyMessage:'No hay opciones disponibles', aria:{close:'Cerrar',pageLabel:'Página {page}'} });
    });
    it.each(['es', 'en'])('sorts and searches accented text in %s and composes actions with the correct case', async language => {
        await setLanguage(language);
        expect(lowerCase('ÑANDÚ')).toBe('ñandú');
        expect(['zeta','Árbol','nube'].sort(compareText)).toEqual(['Árbol','nube','zeta']);
        expect(i18n.global.t('system.confirmAction', { action:lowerCase(i18n.global.t('system.restart')), name:'nginx.service', host:'web-01' })).toBe(language === 'en' ? 'You are about to restart the unit nginx.service on web-01.' : 'Vas a reiniciar la unidad nginx.service en web-01.');
        expect(closeShortcut('Linux')).toBe(language === 'en' ? 'Ctrl W / Ctrl Shift W' : 'Ctrl W / Ctrl Mayús W');
    });
});
