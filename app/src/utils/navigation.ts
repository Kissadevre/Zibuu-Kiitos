import type { Component } from 'vue';
import { i18n } from '../i18n';
import { Server, KeyRound, Folder, Container, SlidersHorizontal, Gamepad2, Monitor, Activity, Workflow, Settings, Cable, UsersRound, ShieldCheck, ArrowLeftRight, Terminal, FileCode, LayoutGrid } from 'lucide-vue-next';
import ZabbixIcon from '../components/ZabbixIcon.vue';
import type { Module, WorkspaceTab } from '../stores/workspace';

/** Rail and workspace tabs deliberately share module identities. */
export const moduleIcons: Record<WorkspaceTab['kind'], Component> = {
    hosts: Server, detail: Server, keys: KeyRound, sftp: Folder, docker: Container,
    system: SlidersHorizontal, minecraft: Gamepad2, desktops: Monitor, monitoring: Activity,
    zabbix: ZabbixIcon, automations: Workflow, settings: Settings, tunnels: Cable,
    identities: UsersRound, known: ShieldCheck, portable: ArrowLeftRight,
    terminal: Terminal, editor: FileCode, 'vnc-desktop': Monitor, 'vnc-mosaic': LayoutGrid,
};
export const railModules = ['hosts', 'keys', 'sftp', 'docker', 'system', 'minecraft', 'desktops', 'monitoring', 'zabbix', 'automations'] as const satisfies readonly Module[];
export const optionalModules = railModules.filter((module): module is Exclude<typeof railModules[number], 'hosts'> => module !== 'hosts');
export const backgroundModules = ['monitoring', 'zabbix', 'automations'] as const;
export const accessModules = ['tunnels', 'identities', 'known', 'portable'] as const satisfies readonly Module[];
export const settingsSections = ['security', 'backup', 'audit', 'appearance', 'modules', 'terminal', 'general', 'about'] as const;
export type SettingsSection = typeof settingsSections[number];
export function isMacPlatform(userAgent: string) { return /Mac|iPhone|iPad|iPod/.test(userAgent); }
export function searchShortcut(userAgent: string) { return isMacPlatform(userAgent) ? '⌘ K' : 'Ctrl K'; }
export function closeShortcut(userAgent: string) { return isMacPlatform(userAgent) ? '⌘ W' : i18n.global.t('app.closeShortcut'); }
export function isCloseShortcut(event: KeyboardEvent, userAgent: string) {
    return event.key.toLowerCase() === 'w' && !event.altKey && (isMacPlatform(userAgent) ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey);
}
