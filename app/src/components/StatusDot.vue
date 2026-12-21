<script setup lang="ts">
import { Circle, CircleHelp } from "lucide-vue-next";
defineProps<{ active?: boolean; label: string }>();
</script>
<template>
  <span class="status-dot" :class="{ up: active }"
    ><Circle v-if="active" :size="10" fill="currentColor" /><CircleHelp
      v-else
      :size="14"
    />{{ label }}</span
  >
</template>
