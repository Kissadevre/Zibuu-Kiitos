/** Endpoint paths follow the local machine's syntax; SSH endpoints are always POSIX. */
export interface EndpointPath {
  root: string;
  segments: string[];
  separator: '/' | '\\';
}
export function splitEndpointPath(endpoint: string, path: string): EndpointPath {
  if (endpoint !== 'local' || !(/^[a-z]:/i.test(path) || path.includes('\\'))) {
    return { root: '/', segments: path.split('/').filter(Boolean), separator: '/' };
  }
  const native = path.replace(/\//g, '\\');
  const unc = /^\\\\([^\\]+)\\([^\\]+)/.exec(native);
  if (unc) {
    return { root: unc[0], segments: native.slice(unc[0].length).split('\\').filter(Boolean), separator: '\\' };
  }
  const drive = /^[a-z]:/i.exec(native);
  return {
    root: drive ? `${drive[0]}\\` : '\\',
    segments: native.slice(drive?.[0].length ?? 0).split('\\').filter(Boolean),
    separator: '\\',
  };
}
function compose({ root, segments, separator }: EndpointPath): string {
  return root + (segments.length && !root.endsWith(separator) ? separator : '') + segments.join(separator);
}
export function joinEndpointPath(endpoint: string, directory: string, child: string): string {
  const path = splitEndpointPath(endpoint, directory);
  return compose({ ...path, segments: [...path.segments, child] });
}
export function parentEndpointPath(endpoint: string, value: string): string {
  const path = splitEndpointPath(endpoint, value);
  return compose({ ...path, segments: path.segments.slice(0, -1) });
}
export function endpointBasename(endpoint: string, value: string): string {
  const path = splitEndpointPath(endpoint, value);
  return path.segments[path.segments.length - 1] ?? path.root;
}
export function endpointBreadcrumbs(endpoint: string, value: string) {
  const path = splitEndpointPath(endpoint, value);
  return path.segments.map((name, index) => ({ name, path: compose({ ...path, segments: path.segments.slice(0, index + 1) }) }));
}
