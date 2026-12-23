import { EditorView } from '@codemirror/view';
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import { tags } from '@lezer/highlight';

export function editorTheme(dark: boolean) {
  return [EditorView.theme({
    '&': { height: '100%', color: 'var(--ink)', backgroundColor: 'var(--body)', fontSize: '14px' },
    '.cm-scroller': { overflow: 'auto', fontFamily: 'var(--font-mono)' },
    '.cm-content': { caretColor: 'var(--link)' },
    '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--link)' },
    '.cm-gutters': { backgroundColor: 'var(--surface)', color: 'var(--muted)', borderColor: 'var(--border)' },
    '.cm-activeLine, .cm-activeLineGutter': { backgroundColor: 'var(--surface-hover)' },
    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection': { backgroundColor: 'var(--selected) !important' },
    '.cm-panels, .cm-tooltip': { color: 'var(--ink)', backgroundColor: 'var(--surface)', borderColor: 'var(--border)' },
    '.cm-textfield, .cm-button': { color: 'var(--ink)', background: 'var(--body)', border: '1px solid var(--border)', borderRadius: 'var(--radius-control)' },
    '.cm-searchMatch': { backgroundColor: 'var(--warning-bg)', outline: '1px solid var(--warning)' },
  }, { dark }), syntaxHighlighting(HighlightStyle.define([
    { tag: tags.keyword, color: 'var(--accent-ink)' },
    { tag: [tags.string, tags.attributeValue], color: 'var(--link)' },
    { tag: [tags.number, tags.bool], color: 'var(--warning-ink)' },
    { tag: [tags.comment, tags.meta], color: 'var(--muted)' },
    { tag: [tags.propertyName, tags.typeName, tags.tagName], color: 'var(--link)' },
    { tag: tags.invalid, color: 'var(--danger-ink)' },
  ]))];
}
