/** Keep fixed column choices; automatic columns respect the available workspace. */
export function mosaicColumns(count: number, columns: number, width: number) {
  if (columns > 0) return Math.min(8, Math.max(1, columns));
  return Math.max(1, Math.min(Math.ceil(Math.sqrt(count)), Math.floor(width / 220) || 1));
}
export function moveDesktop(ids: string[], index: number, delta: number) {
  const result = [...ids], target = index + delta;
  if (index < 0 || index >= ids.length || target < 0 || target >= ids.length) return result;
  [result[index], result[target]] = [result[target]!, result[index]!];
  return result;
}
export function vncError(error: unknown) {
  const e = error as { code?: string; detail?: string; message?: string } | undefined;
  const code = e?.code || 'vnc_protocol';
  return { key: `vnc.errors.${['vnc_auth', 'vnc_password_required', 'vnc_unsupported_auth', 'vnc_timeout', 'vnc_io', 'vnc_refused', 'vnc_too_many', 'vnc_closed', 'vnc_protocol'].includes(code) ? code : 'vnc_protocol'}`, detail: e?.detail || e?.message || '', editable: ['vnc_auth', 'vnc_password_required', 'vnc_unsupported_auth'].includes(code) };
}
export const specialKeys = [
  { id: 'cad', key: 0, modifiers: [] },
  ...Array.from({ length: 12 }, (_, i) => ({ id: `f${i + 1}`, key: 0xffbe + i, modifiers: [0xffe3, 0xffe9] })),
  { id: 'super', key: 0xffeb, modifiers: [] },
  { id: 'altTab', key: 0xff09, modifiers: [0xffe9] },
  { id: 'escape', key: 0xff1b, modifiers: [] },
  { id: 'print', key: 0xff61, modifiers: [] },
];
