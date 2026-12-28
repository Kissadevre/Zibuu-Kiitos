<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { PanelsTopLeft, Pencil, RefreshCw, Trash2 } from 'lucide-vue-next';
import { useWorkspace } from '../stores/workspace';
const s = useWorkspace(), { t } = useI18n(), root = ref<HTMLElement>();
// A <details> stays open on its own: close it like any other menu.
function closeMenus(event?: Event) {
  root.value?.querySelectorAll('details[open]').forEach(menu => { if (!event || !menu.contains(event.target as HTMLElement)) menu.removeAttribute('open'); });
}
function escape(event: KeyboardEvent) {
  const menu = (event.target as HTMLElement).closest('details[open]');
  if (menu) { menu.removeAttribute('open'); menu.querySelector('summary')?.focus(); }
}
function act(kind: 'rename' | 'update' | 'delete', id: string) { closeMenus(); s.workspaceAction = { kind, id }; }
onMounted(() => document.addEventListener('pointerdown', closeMenus));
onBeforeUnmount(() => document.removeEventListener('pointerdown', closeMenus));
</script>
<template>
  <section ref="root" class="saved-workspaces" :aria-label="t('workspace.title')">
    <div v-if="s.savedWorkspaces.length" class="sidebar-section-title">{{ t('workspace.title') }}</div>
    <div v-for="saved in s.savedWorkspaces" :key="saved.id" class="saved-workspace-row">
      <button class="sidebar-item workspace-open" :aria-label="t('workspace.openNamed', { name: saved.name })" @click="s.run(() => s.openWorkspace(saved))"><PanelsTopLeft :size="16" /><span>{{ saved.name }}</span></button>
      <details class="workspace-menu" @keydown.esc="escape">
        <summary :aria-label="t('workspace.actions', { name: saved.name })">···</summary>
        <div class="workspace-menu-items">
          <button class="sidebar-item" @click="act('rename', saved.id)"><Pencil :size="16" />{{ t('workspace.rename') }}</button>
          <button class="sidebar-item" @click="act('update', saved.id)"><RefreshCw :size="16" />{{ t('workspace.update') }}</button>
          <button class="sidebar-item danger-text" @click="act('delete', saved.id)"><Trash2 :size="16" />{{ t('app.delete') }}</button>
        </div>
      </details>
    </div>
    <button class="sidebar-item" @click="s.workspaceAction = { kind: 'save' }"><PanelsTopLeft :size="16" /><span>{{ t('workspace.saveTabs') }}</span></button>
  </section>
</template>
