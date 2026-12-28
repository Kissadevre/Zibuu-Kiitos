<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref, watch } from 'vue';
import { basicSetup } from 'codemirror';
import { EditorState, Compartment, Prec } from '@codemirror/state';
import { EditorView, keymap } from '@codemirror/view';
import { foldService } from '@codemirror/language';
import { indentationFold } from '../editor/folding';
import { languageFor } from '../utils/editor';
import { openSearchPanel, gotoLine } from '@codemirror/search';
import { languageExtension } from '../editor/languages';
import { editorTheme } from '../theme/editor';
import { editorPhrases, translateEditorPanels } from '../editor/phrases';
import { useI18n } from 'vue-i18n';
const props = defineProps<{ modelValue: string; path: string; readonly?: boolean; wrap: boolean; active: boolean }>();
const emit = defineEmits<{ 'update:modelValue': [text: string]; save: [] }>();
const { t, locale } = useI18n(), root = ref<HTMLElement>();
const wrapping = new Compartment(), theme = new Compartment(), editable = new Compartment();
let view: EditorView | undefined, disposed = false, observer: MutationObserver | undefined;
onMounted(async () => {
  const language = await languageExtension(props.path);
  if (disposed || !root.value) return;
  view = new EditorView({ parent: root.value, state: EditorState.create({ doc: props.modelValue, extensions: [
    basicSetup, language, EditorState.phrases.of(editorPhrases()), EditorView.contentAttributes.of(() => ({ 'aria-label': t('editor.content') })),
    ['nginx', 'shell', 'properties', 'toml', 'kotlin', 'dockerfile'].includes(languageFor(props.path)) ? foldService.of(indentationFold) : [],
    editable.of([EditorState.readOnly.of(!!props.readonly), EditorView.editable.of(!props.readonly)]),
    wrapping.of(props.wrap ? EditorView.lineWrapping : []),
    theme.of(editorTheme(document.documentElement.classList.contains('dark'))),
    Prec.highest(keymap.of([{ key: 'Mod-s', run: () => { emit('save'); return true; } }])),
    EditorView.updateListener.of(update => { if (update.docChanged) emit('update:modelValue', update.state.doc.toString()); }),
  ] }) });
  observer = new MutationObserver(() => view?.dispatch({ effects: theme.reconfigure(editorTheme(document.documentElement.classList.contains('dark'))) }));
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] });
});
watch(locale, () => {
  if (!view) return;
  view.dispatch({});
  translateEditorPanels(view);
});
watch(() => props.modelValue, text => { if (view && text !== view.state.doc.toString()) view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } }); });
watch(() => props.readonly, value => view?.dispatch({ effects: editable.reconfigure([EditorState.readOnly.of(!!value), EditorView.editable.of(!value)]) }));
watch(() => props.wrap, value => view?.dispatch({ effects: wrapping.reconfigure(value ? EditorView.lineWrapping : []) }));
watch(() => props.active, active => { if (active) view?.requestMeasure(); });
onBeforeUnmount(() => { disposed = true; observer?.disconnect(); view?.destroy(); });
defineExpose({ search: () => view && openSearchPanel(view), goToLine: () => view && gotoLine(view) });
</script>
<template><div ref="root" class="code-editor" /></template>
