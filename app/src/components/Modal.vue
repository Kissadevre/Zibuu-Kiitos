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
// ends: keep it on the field in use, or what is being typed lands in another.
function keepFocus(event: Event) {
  content.value?.querySelectorAll('[autofocus]').forEach(element => element.removeAttribute('autofocus'));
  (event.target as HTMLElement).setAttribute('autofocus', '');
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
    @update:visible="emit('close')"
    >
<div ref="content" class="dialog-fields" @focusin="keepFocus"><slot /></div><template v-if="$slots.footer" #footer
      >
<slot name="footer" />
</template
  >
</Dialog>
</template>
