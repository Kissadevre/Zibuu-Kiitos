import { describe, expect, it } from 'vitest';
import { endpointBasename, endpointBreadcrumbs, joinEndpointPath, parentEndpointPath, splitEndpointPath } from '../src/utils/paths';

describe('native local and POSIX remote endpoint paths', () => {
  it('keeps POSIX local and remote paths unchanged', () => {
    for (const endpoint of ['local', 'web-01']) {
      expect(splitEndpointPath(endpoint, '/home/operador/proyecto')).toEqual({ root: '/', separator: '/', segments: ['home', 'operador', 'proyecto'] });
      expect(parentEndpointPath(endpoint, '/home/operador/proyecto/')).toBe('/home/operador');
      expect(parentEndpointPath(endpoint, '/home')).toBe('/');
      expect(parentEndpointPath(endpoint, '/')).toBe('/');
      expect(joinEndpointPath(endpoint, '/', 'assets')).toBe('/assets');
      expect(joinEndpointPath(endpoint, '/home/', 'assets')).toBe('/home/assets');
      expect(endpointBreadcrumbs(endpoint, '/home/operador')).toEqual([{ name: 'home', path: '/home' }, { name: 'operador', path: '/home/operador' }]);
    }
  });
  it('navigates Windows drive paths without crossing the drive root', () => {
    const path = String.raw`C:\Users\operador\proyecto`;
    expect(splitEndpointPath('local', path)).toEqual({ root: 'C:\\', separator: '\\', segments: ['Users', 'operador', 'proyecto'] });
    expect(endpointBreadcrumbs('local', path)).toEqual([
      { name: 'Users', path: String.raw`C:\Users` },
      { name: 'operador', path: String.raw`C:\Users\operador` },
      { name: 'proyecto', path },
    ]);
    expect(parentEndpointPath('local', path)).toBe(String.raw`C:\Users\operador`);
    expect(parentEndpointPath('local', 'C:\\Users')).toBe('C:\\');
    expect(parentEndpointPath('local', 'C:\\')).toBe('C:\\');
    expect(joinEndpointPath('local', 'C:\\', 'Users')).toBe('C:\\Users');
    expect(joinEndpointPath('local', path, 'Nueva carpeta')).toBe(path + '\\Nueva carpeta');
    expect(endpointBasename('local', path)).toBe('proyecto');
  });
  it('detects drive letters with forward or mixed separators and backslash-rooted paths', () => {
    expect(parentEndpointPath('local', 'd:/Users/operador/')).toBe('d:\\Users');
    expect(joinEndpointPath('local', 'd:/Users\\operador/', 'assets')).toBe('d:\\Users\\operador\\assets');
    expect(splitEndpointPath('local', 'D:').root).toBe('D:\\');
    expect(parentEndpointPath('local', '\\Users\\operador')).toBe('\\Users');
    expect(parentEndpointPath('local', '\\')).toBe('\\');
  });
  it('keeps UNC server/share together as an indivisible root', () => {
    const root = String.raw`\\files.example.com\share`;
    const path = root + String.raw`\equipo\proyecto`;
    expect(splitEndpointPath('local', path)).toEqual({ root, separator: '\\', segments: ['equipo', 'proyecto'] });
    expect(endpointBreadcrumbs('local', path)).toEqual([{ name: 'equipo', path: root + '\\equipo' }, { name: 'proyecto', path }]);
    expect(parentEndpointPath('local', path)).toBe(root + '\\equipo');
    expect(parentEndpointPath('local', root + '\\equipo')).toBe(root);
    expect(parentEndpointPath('local', root + '\\')).toBe(root);
    expect(parentEndpointPath('local', root)).toBe(root);
    expect(joinEndpointPath('local', root, 'carpeta')).toBe(root + '\\carpeta');
  });
  it('never interprets remote backslashes or drive-like filenames as Windows syntax', () => {
    expect(splitEndpointPath('web-01', String.raw`/var/C:\Users/archivo`)).toEqual({ root: '/', separator: '/', segments: ['var', String.raw`C:\Users`, 'archivo'] });
    expect(joinEndpointPath('web-01', String.raw`/var/C:\Users`, 'archivo')).toBe(String.raw`/var/C:\Users/archivo`);
    expect(parentEndpointPath('web-01', String.raw`/var/C:\Users/archivo`)).toBe(String.raw`/var/C:\Users`);
  });
});
