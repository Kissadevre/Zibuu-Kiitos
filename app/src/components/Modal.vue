<script setup lang="ts">
import Dialog from "primevue/dialog";
import {useI18n} from "vue-i18n";
import { nextTick, ref } from 'vue';
const content = ref<HTMLElement>();
async function focusFirstField() {
  await nextTick();
  const field = content.value?.querySelector<HTMLElement>('input:not([type="hidden"]):not(:disabled), select:not(:disabled), textarea:not(:disabled), [contenteditable="true"]');
  if (field) { field.setAttribute('autofocus', ''); field.focus(); }
}
// PrimeVue focuses the [autofocus] element again when the opening animation
// ends: keep it on the field or footer button in use, or what is being typed
// lands in another.
function keepFocus(event: Event) {
  const target = event.target as HTMLElement, dialog = event.currentTarget as HTMLElement;
  if (target === dialog) return;
  dialog.querySelectorAll('[autofocus]').forEach(element => element.removeAttribute('autofocus'));
  target.setAttribute('autofocus', '');
}
const {t}=useI18n();
defineProps<{ title: string; wide?: boolean; blocking?: boolean }>();
const emit = defineEmits<{ close: [] }>();
</script>
<template>
  <Dialog
    :visible="true"
    modal
    :header="title"
    :style="{ width: wide ? '760px' : '520px', maxWidth: '94vw' }"
    :closeButtonProps="{ severity: 'secondary', variant: 'text', rounded: true, 'aria-label': t('app.close') }"
    :draggable="false"
    :closable="!blocking"
    :closeOnEscape="!blocking"
    :dismissableMask="false"
    @show="focusFirstField"
    @focusin="keepFocus"
    @update:visible="emit('close')"
    >
<div ref="content" class="dialog-fields"><slot /></div><template v-if="$slots.footer" #footer
      >
<slot name="footer" />
</template
  >
</Dialog>
</template>
