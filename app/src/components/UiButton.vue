<script setup lang="ts">
import Button from "primevue/button";
defineProps<{
  label?: string;
  primary?: boolean;
  danger?: boolean;
  iconOnly?: boolean;
}>();
</script>
<template>
  <Button
    :label="label"
    :severity="danger ? 'danger' : primary ? 'primary' : 'secondary'"
    :outlined="!primary"
    :class="{ 'icon-button': iconOnly }"
    >
<slot>{{ label }}</slot>
</Button
  >
</template>
