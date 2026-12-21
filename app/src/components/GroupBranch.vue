<script setup lang="ts">
import { computed, ref } from "vue";
import { ChevronRight, Folder, Pencil } from "lucide-vue-next";
import { useWorkspace } from "../stores/workspace";
import { hosts as hostApi } from "../api";
import type { Group } from "../api";
import { useI18n } from "vue-i18n";
const props = defineProps<{ group: Group; depth?: number }>(),
  emit = defineEmits<{ edit: [Group] }>(),
  s = useWorkspace(),
  { t } = useI18n();
const expanded = ref(true),
  children = computed(() =>
    s.groups.filter((g) => g.parent_id === props.group.id),
  );
const count = computed(() => {
 const ids = new Set([props.group.id]); for(let i=0;i<s.groups.length;i++)s.groups.forEach(g=>{if(g.parent_id&&ids.has(g.parent_id))ids.add(g.id)})
 return s.hosts.filter(h=>h.group_id&&ids.has(h.group_id)).length
});
function filter() {
  s.groupFilter = props.group.id;
  s.favorites = false;
}
async function drop(e: DragEvent) {
  const id = e.dataTransfer?.getData("kiitos/host");
  if (id)
    await s.run(async () => {
      await hostApi.move([id], props.group.id);
      await s.refresh();
    });
}
</script>
<template>
  <div class="group-branch">
    <div
      class="group-line"
      :class="{ selected: s.groupFilter === group.id }"
      :style="{ paddingLeft: `${(depth || 0) * 14 + 4}px` }"
      @dragover.prevent
      @drop.prevent="drop"
    >
      <button
        class="plain disclosure"
        :aria-label="t('hosts.toggleGroup',{name:group.name})"
        :aria-expanded="expanded"
        @click="expanded = !expanded"
      >
        <ChevronRight :size="14" :class="{ rotated: expanded }" />
</button
      ><button class="plain group-label" @click="filter">
        <Folder
          :size="17"
          :style="{ color: group.color || undefined }"
        /><span>{{ group.name }}</span
        ><span class="count">{{ count }}</span>
</button
      ><button
        class="plain edit-group"
        :aria-label="`${t('app.edit')} ${group.name}`"
        @click="emit('edit', group)"
      >
        <Pencil :size="12" />
      </button>
    </div>
    <template v-if="expanded"
      >
<GroupBranch
        v-for="child in children"
        :key="child.id"
        :group="child"
        :depth="(depth || 0) + 1"
        @edit="emit('edit', $event)"
    />
</template>
  </div>
</template>
