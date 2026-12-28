<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { MergeView } from '@codemirror/merge';
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { basicSetup } from 'codemirror';
import { editorTheme } from '../theme/editor';
import { editorPhrases, translateEditorPanels } from '../editor/phrases';
import { useI18n } from 'vue-i18n';
const props = defineProps<{ remote: string; local: string }>();
const root = ref<HTMLElement>(), { t, locale } = useI18n();
let merge: MergeView | undefined;
onMounted(() => {
  const extensions = [basicSetup, EditorState.readOnly.of(true), EditorView.editable.of(false), EditorView.lineWrapping, EditorState.phrases.of(editorPhrases()), ...editorTheme(document.documentElement.classList.contains('dark'))];
  merge = new MergeView({ parent: root.value, a: { doc: props.remote, extensions }, b: { doc: props.local, extensions }, highlightChanges: true, gutter: true });
});
watch(locale, () => { for (const view of [merge?.a, merge?.b]) if (view) { view.dispatch({}); translateEditorPanels(view); } });
onBeforeUnmount(() => merge?.destroy());
</script>
<template><div class="diff-labels"><strong>{{ t('editor.remoteVersion') }}</strong><strong>{{ t('editor.yourVersion') }}</strong></div><div ref="root" class="editor-diff" /></template>
