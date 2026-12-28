import { readdirSync, readFileSync } from 'node:fs';
import { resolve, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import ts from 'typescript';
import { parse } from 'vue/compiler-sfc';
import { es } from '../src/locales';

const root = resolve('src');
const walk = (dir: string): string[] => readdirSync(dir, { withFileTypes: true }).flatMap(item => item.isDirectory() ? ['locales', 'mock'].includes(item.name) ? [] : walk(resolve(dir, item.name)) : /\.(vue|ts)$/.test(item.name) ? [resolve(dir, item.name)] : []);
const sources = walk(root).map(path => ({ path: relative(root, path), text: readFileSync(path, 'utf8') }));
const spanish = /[áéíóúüñ¿¡]|\b(?:Cancelar|Guardar|Borrar|Contrase(?:n|ñ)a|Ajustes|Conectar|Desconectar|Cargando|Cerrar|Seleccionar|Reintentar|Restaurar|Desbloquear|Crear|Nombre|Iniciar|Detener|Anterior|Siguiente)\b/i;
function literals(script: string) {
  const values: string[] = [];
  const visit = (node: ts.Node) => { if (ts.isStringLiteralLike(node)) values.push(node.text); ts.forEachChild(node, visit); };
  visit(ts.createSourceFile('source.ts', script, ts.ScriptTarget.Latest, true));
  return values;
}
describe('translation source invariants', () => {
  it('keeps Spanish UI text in the locale files, excluding mock fixtures', () => {
    const violations = sources.flatMap(({ path, text }) => {
      const sfc = path.endsWith('.vue') ? parse(text).descriptor : undefined;
      const script = sfc ? [sfc.script?.content, sfc.scriptSetup?.content].filter(Boolean).join('\n') : text;
      const template = sfc?.template?.content.replace(/<!--[\s\S]*?-->/g, '') ?? '';
      return [...literals(script), template].filter(value => spanish.test(value)).map(value => `${path}: ${value.slice(0, 100)}`);
    });
    expect(violations).toEqual([]);
    expect(spanish.test('Cancelar')).toBe(true);
    expect(spanish.test('Conexión')).toBe(true);
  });
  it('resolves every static t key against the reference catalog', () => {
    const missing = sources.flatMap(({ path, text }) => [...text.matchAll(/\bt\(\s*(['"`])([^'"`]+)\1\s*[,)]/g)].filter(match => !match[2]!.includes('${')).filter(match => {
      let value: unknown = es;
      for (const part of match[2]!.split('.')) value = value && typeof value === 'object' ? (value as Record<string, unknown>)[part] : undefined;
      return typeof value !== 'string';
    }).map(match => `${path}: ${match[2]}`));
    expect(missing).toEqual([]);
  });
});
