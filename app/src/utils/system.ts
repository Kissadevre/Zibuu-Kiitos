import { lowerCase, compareText } from './locale';
import type { SystemUnit, UnitAction } from '../bindings';
export type UnitFilter = 'all' | 'running' | 'failed' | 'inactive';
export type FileStateFilter = 'all' | 'enabled' | 'disabled';
export function filterUnits(units: SystemUnit[], text = '', state: UnitFilter = 'all', fileState: FileStateFilter = 'all') {
  const words = lowerCase(text.trim()).split(/\s+/).filter(Boolean);
  return units.filter(unit => words.every(word => lowerCase(`${unit.name} ${unit.description}`).includes(word))
    && (state === 'all' || (state === 'running' ? unit.active === 'active' && unit.sub === 'running' : unit.active === state))
    && (fileState === 'all' || unit.unit_file_state === fileState || unit.unit_file_state === `${fileState}-runtime`))
    .sort((a, b) => Number(b.active === 'failed') - Number(a.active === 'failed') || compareText(a.name, b.name));
}
export function unitCounts(units: SystemUnit[]) {
  return { total: units.length, failed: units.filter(u => u.active === 'failed').length, running: units.filter(u => u.active === 'active' && u.sub === 'running').length };
}
export function unitActions(unit: SystemUnit): UnitAction[] {
  const actions: UnitAction[] = [];
  const masked = unit.load === 'masked' || unit.unit_file_state.startsWith('masked');
  if (!masked && ['inactive', 'failed'].includes(unit.active)) actions.push('start');
  if (['active', 'activating', 'reloading'].includes(unit.active)) {
    actions.push('stop');
    if (!masked) actions.push('restart');
    if (unit.active === 'active' && unit.sub === 'running' && !masked) actions.push('reload');
  }
  if (unit.unit_file_state === 'disabled') actions.push('enable');
  if (['enabled', 'enabled-runtime'].includes(unit.unit_file_state)) actions.push('disable');
  return actions;
}
export function needsUnitConfirmation(unit: SystemUnit, action: UnitAction) { return unit.critical && ['stop', 'restart', 'disable'].includes(action); }
export function canConfirmUnit(unit: SystemUnit, action: UnitAction, typed: string) { return !needsUnitConfirmation(unit, action) || typed === unit.name; }
export function validLogPath(path: string) { return path.trim().startsWith('/') && !path.includes('\0') && path.trim().length <= 4096; }
/** Journal units: like the backend's `safe_unit` (`\\` for systemd's escaped names, no `/`). */
export function validUnitName(target: string) { return /^[a-zA-Z0-9@._:\\][a-zA-Z0-9@._:\\-]*$/.test(target) && target.length <= 256; }
/** Docker containers: like the backend's `safe_name` (`/` allowed, no `\\`). */
export function validContainerName(target: string) { return /^[a-zA-Z0-9@._:/][a-zA-Z0-9@._:/-]*$/.test(target) && target.length <= 256; }
/** Kept for callers that accept either; prefer the specific checks above. */
export function validLogTarget(target: string) { return validUnitName(target) || validContainerName(target); }
