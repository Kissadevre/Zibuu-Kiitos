<script setup lang="ts">
defineProps<{ size?: number }>();
</script>
<template>
  <span class="zabbix-icon" aria-hidden="true" :style="size ? { width: `${size}px`, height: `${size}px`, fontSize: size <= 16 ? 'var(--text-11)' : 'var(--text-14)' } : undefined">Z</span>
</template>
