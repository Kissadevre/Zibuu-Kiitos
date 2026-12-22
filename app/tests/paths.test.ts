import { describe, expect, it } from 'vitest';
import { endpointBasename, endpointBreadcrumbs, joinEndpointPath, parentEndpointPath, splitEndpointPath, isAbsoluteEndpointPath } from '../src/utils/paths';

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
    expect(splitEndpointPath('local', path, 'windows')).toEqual({ root: 'C:\\', separator: '\\', segments: ['Users', 'operador', 'proyecto'] });
    expect(endpointBreadcrumbs('local', path, 'windows')).toEqual([
      { name: 'Users', path: String.raw`C:\Users` },
      { name: 'operador', path: String.raw`C:\Users\operador` },
      { name: 'proyecto', path },
    ]);
    expect(parentEndpointPath('local', path, 'windows')).toBe(String.raw`C:\Users\operador`);
    expect(parentEndpointPath('local', 'C:\\Users', 'windows')).toBe('C:\\');
    expect(parentEndpointPath('local', 'C:\\', 'windows')).toBe('C:\\');
    expect(joinEndpointPath('local', 'C:\\', 'Users', 'windows')).toBe('C:\\Users');
    expect(joinEndpointPath('local', path, 'Nueva carpeta', 'windows')).toBe(path + '\\Nueva carpeta');
    expect(endpointBasename('local', path, 'windows')).toBe('proyecto');
  });
  it('detects drive letters with forward or mixed separators and backslash-rooted paths', () => {
    expect(parentEndpointPath('local', 'd:/Users/operador/', 'windows')).toBe('d:\\Users');
    expect(joinEndpointPath('local', 'd:/Users\\operador/', 'assets', 'windows')).toBe('d:\\Users\\operador\\assets');
    expect(splitEndpointPath('local', 'D:', 'windows').root).toBe('D:\\');
    expect(parentEndpointPath('local', '\\Users\\operador', 'windows')).toBe('\\Users');
    expect(parentEndpointPath('local', '\\', 'windows')).toBe('\\');
  });
  it('keeps UNC server/share together as an indivisible root', () => {
    const root = String.raw`\\files.example.com\share`;
    const path = root + String.raw`\equipo\proyecto`;
    expect(splitEndpointPath('local', path, 'windows')).toEqual({ root, separator: '\\', segments: ['equipo', 'proyecto'] });
    expect(endpointBreadcrumbs('local', path, 'windows')).toEqual([{ name: 'equipo', path: root + '\\equipo' }, { name: 'proyecto', path }]);
    expect(parentEndpointPath('local', path, 'windows')).toBe(root + '\\equipo');
    expect(parentEndpointPath('local', root + '\\equipo', 'windows')).toBe(root);
    expect(parentEndpointPath('local', root + '\\', 'windows')).toBe(root);
    expect(parentEndpointPath('local', root, 'windows')).toBe(root);
    expect(joinEndpointPath('local', root, 'carpeta', 'windows')).toBe(root + '\\carpeta');
  });
  it('preserves backslashes and drive-like names on POSIX local endpoints', () => {
    const path = String.raw`/home/C:\Users/dir\name`;
    for (const os of ['linux', 'macos', undefined]) {
      expect(splitEndpointPath('local', path, os)).toEqual({ root: '/', separator: '/', segments: ['home', String.raw`C:\Users`, String.raw`dir\name`] });
      expect(joinEndpointPath('local', path, String.raw`child\name`, os)).toBe(path + String.raw`/child\name`);
      expect(parentEndpointPath('local', path, os)).toBe(String.raw`/home/C:\Users`);
      expect(endpointBreadcrumbs('local', path, os).at(-1)).toEqual({ name: String.raw`dir\name`, path });
    }
  });
  it('requires fully qualified paths in the selected endpoint syntax', () => {
    for (const value of ['assets', '../assets', '', '~', String.raw`C:\assets`]) {
      expect(isAbsoluteEndpointPath('web-01', value, 'windows')).toBe(false);
      expect(isAbsoluteEndpointPath('local', value, 'linux')).toBe(false);
    }
    for (const value of [String.raw`C:\assets`, 'D:/', String.raw`\\server\share`, '//server/share/assets']) expect(isAbsoluteEndpointPath('local', value, 'windows')).toBe(true);
    for (const value of ['assets', 'C:assets', 'C:', '/assets', String.raw`\assets`, String.raw`\\server`]) expect(isAbsoluteEndpointPath('local', value, 'windows')).toBe(false);
    expect(isAbsoluteEndpointPath('web-01', String.raw`/var/dir\name`, 'windows')).toBe(true);
  });
  it('never interprets remote backslashes or drive-like filenames as Windows syntax', () => {
    expect(splitEndpointPath('web-01', String.raw`/var/C:\Users/archivo`)).toEqual({ root: '/', separator: '/', segments: ['var', String.raw`C:\Users`, 'archivo'] });
    expect(joinEndpointPath('web-01', String.raw`/var/C:\Users`, 'archivo')).toBe(String.raw`/var/C:\Users/archivo`);
    expect(parentEndpointPath('web-01', String.raw`/var/C:\Users/archivo`)).toBe(String.raw`/var/C:\Users`);
  });
});
