<script setup lang="ts">
import Button from "primevue/button";
import { LoaderCircle } from "lucide-vue-next";
import { nextTick, ref, watch } from "vue";
const props = defineProps<{
  label?: string;
  primary?: boolean;
  danger?: boolean;
  iconOnly?: boolean;
  loading?: boolean;
  disabled?: boolean;
}>();
const button = ref<{ $el: HTMLElement }>();
let restoreFocus = false;
watch(() => props.loading, loading => {
  if (loading) {
    restoreFocus = document.activeElement === button.value?.$el;
  } else if (restoreFocus) {
    restoreFocus = false;
    void nextTick(() => {
      const element = button.value?.$el;
      // Restore focus lost to native disabling, without overriding a user's new focus.
      if (element?.isConnected && !props.disabled && !props.loading && document.activeElement === document.body)
        element.focus();
    });
  }
}, { flush: "sync" });
</script>
<template>
  <Button
    ref="button"
    :label="label"
    :loading="loading"
    :disabled="disabled || loading"
    :aria-busy="loading ? 'true' : undefined"
    :severity="danger ? 'danger' : primary ? 'primary' : 'secondary'"
    :outlined="!primary"
    :class="{ 'icon-button': iconOnly }"
    >
<LoaderCircle v-if="loading" class="ui-button-spinner" :size="16" aria-hidden="true" />
<slot v-if="!loading || !iconOnly">{{ label }}</slot>
</Button
  >
</template>
