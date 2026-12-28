<script setup lang="ts">
import { moduleIcons } from '../utils/navigation';

defineProps<{
  module: keyof typeof moduleIcons;
  title: string;
  hint?: string;
}>();
</script>

<template>
  <div class="empty-state card view-empty-state" data-testid="view-empty-state">
    <component :is="moduleIcons[module]" :size="40" class="view-empty-icon" aria-hidden="true" />
    <h2>{{ title }}</h2>
    <p v-if="hint">{{ hint }}</p>
    <div v-if="$slots.default" class="actions"><slot /></div>
  </div>
</template>

<style scoped>
.view-empty-state {
  width: 100%;
  grid-column: 1 / -1;
}
.actions {
  justify-content: center;
  flex-wrap: wrap;
}
</style>
