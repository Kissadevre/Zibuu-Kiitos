<script setup lang="ts">
import { lowerCase } from "../utils/locale";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { Search, Server, Terminal, PanelsTopLeft } from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import { railModules, accessModules, moduleIcons } from "../utils/navigation";
import Modal from "./Modal.vue";
const emit = defineEmits<{ close: [] }>(),
  s = useWorkspace(),
  { t } = useI18n(),
  query = ref(""),
  active = ref(0);
const items = computed(() =>
  [
    { id: 'save-workspace', label: t('workspace.save'), description: '', icon: PanelsTopLeft, run: () => { s.workspaceAction = { kind: 'save' }; } },
    ...s.savedWorkspaces.map(saved => ({ id: `workspace-${saved.id}`, label: t('workspace.openNamed', { name: saved.name }), description: '', icon: PanelsTopLeft, run: () => { void s.run(() => s.openWorkspace(saved)); } })),
    ...s.hosts.map((h) => ({
      id: h.id,
      label: t("palette.connect", { name: h.name }),
      description: h.address,
      icon: Server,
      run: () => s.connect(h.id),
    })),
    {
      id: "local",
      label: t("app.local"),
      description: "",
      icon: Terminal,
      run: () => s.connect(null),
    },
    ...[...railModules, ...accessModules, 'settings' as const].filter(s.isEnabled).map((module) => ({
      id: module,
      label: t("palette.openModule", { name: t(`modules.${module}`) }),
      description: "",
      icon: moduleIcons[module],
      run: () => s.go(module),
    })),
  ].filter((i) =>
    lowerCase(i.label + " " + i.description).includes(lowerCase(query.value)),
  ),
);
watch(query, () => (active.value = 0));
function select(i: number) {
  const item = items.value[i];
  if (item) {
    item.run();
    emit("close");
  }
}
function key(e: KeyboardEvent) {
  if (e.key === "ArrowDown") {
    e.preventDefault();
    active.value = (active.value + 1) % Math.max(items.value.length, 1);
  }
  if (e.key === "ArrowUp") {
    e.preventDefault();
    active.value =
      (active.value - 1 + items.value.length) % Math.max(items.value.length, 1);
  }
  if (e.key === "Enter") {
    e.preventDefault();
    select(active.value);
  }
}
</script>
<template>
  <Modal :title="t('palette.title')" @close="emit('close')"
    >
<div class="palette" @keydown="key">
      <label class="search-field"
        ><Search :size="18" /><input
          v-model="query"
          :placeholder="t('palette.placeholder')"
          :aria-label="t('palette.placeholder')"
          autofocus
          role="combobox"
          aria-controls="palette-results"
          :aria-activedescendant="
            items[active] ? `command-${items[active]?.id}` : undefined
          "
          aria-expanded="true"
      /></label>
      <div id="palette-results" class="palette-results" role="listbox">
        <button
          v-for="(item, index) in items"
          :id="`command-${item.id}`"
          :key="item.id"
          role="option"
          :aria-selected="index === active"
          :class="{ selected: index === active }"
          @click="select(index)"
          @mousemove="active = index"
        >
          <component :is="item.icon" :size="18" /><span
            >{{ item.label }}<small>{{ item.description }}</small></span
          ><kbd>↵</kbd>
        </button>
        <p v-if="!items.length" class="muted">{{ t("app.noResults") }}</p>
      </div>
      <small class="muted">{{ t("palette.hint") }}</small>
    </div>
</Modal
  >
</template>
