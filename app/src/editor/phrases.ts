import { getDialog, type EditorView } from '@codemirror/view';
import { i18n } from '../i18n';
const phraseKeys: Record<string, string> = {
  "Selection deleted": "codeMirror.selectionDeleted",
  "folded code": "codeMirror.foldedCode",
  "to": "codeMirror.to",
  "unfold": "codeMirror.unfoldAction",
  "Folded lines": "codeMirror.foldedLines",
  "Unfolded lines": "codeMirror.unfoldedLines",
  "$ more lines": "codeMirror.moreLines",
  "$ unchanged lines": "codeMirror.unchangedLines",
  "Accept": "codeMirror.accept",
  "Reject": "codeMirror.reject",
  "Revert this chunk": "codeMirror.revertChunk",
  "current match": "codeMirror.currentMatch",
  "on line": "codeMirror.onLine",
  "replaced $ matches": "codeMirror.replacedMatches",
  "replaced match on line $": "codeMirror.replacedMatch",
  "Find": "codeMirror.find",
  "Replace": "codeMirror.replaceTitle",
  "Replace all": "codeMirror.replaceAllTitle",
  "replace": "codeMirror.replace",
  "replace all": "codeMirror.replaceAll",
  "next": "codeMirror.next",
  "previous": "codeMirror.previous",
  "all": "codeMirror.all",
  "match case": "codeMirror.matchCase",
  "regexp": "codeMirror.regexp",
  "by word": "codeMirror.byWord",
  "close": "codeMirror.close",
  "Go to line": "codeMirror.goToLine",
  "go": "codeMirror.go",
  "Fold line": "codeMirror.fold",
  "Unfold line": "codeMirror.unfold",
  "No diagnostics": "codeMirror.noDiagnostics",
  "Control character": "codeMirror.controlCharacter",
};
/** Read translations when CodeMirror requests them, without reconfiguring its state. */
export function editorPhrases(): Record<string, string> {
  const phrases: Record<string, string> = {};
  for (const [phrase, key] of Object.entries(phraseKeys)) Object.defineProperty(phrases, phrase, { enumerable: true, get: () => i18n.global.t(key) });
  return phrases;
}

/** CodeMirror builds panel labels once. Update only text, retaining all input state. */
export function translateEditorPanels(view: EditorView) {
  const t = i18n.global.t;
  for (const marker of view.dom.querySelectorAll('.cm-foldGutter [title]')) marker.setAttribute('title', t(marker.textContent === '⌄' ? 'codeMirror.fold' : 'codeMirror.unfold'));
  for (const folded of view.dom.querySelectorAll('.cm-foldPlaceholder')) { folded.setAttribute('aria-label', t('codeMirror.foldedCode')); folded.setAttribute('title', t('codeMirror.unfoldAction')); }
  const search = view.dom.querySelector('.cm-search');
  for (const [name, key] of [['search', 'find'], ['replace', 'replaceTitle']]) {
    const input = search?.querySelector(`input[name="${name}"]`);
    input?.setAttribute('aria-label', t(`codeMirror.${key}`));
    input?.setAttribute('placeholder', t(`codeMirror.${key}`));
  }
  for (const [name, key] of [['next', 'next'], ['prev', 'previous'], ['select', 'all'], ['replace', 'replace'], ['replaceAll', 'replaceAll']]) {
    const button = search?.querySelector(`button[name="${name}"]`);
    if (button) button.textContent = t(`codeMirror.${key}`);
  }
  for (const [name, key] of [['case', 'matchCase'], ['re', 'regexp'], ['word', 'byWord']]) {
    const label = search?.querySelector(`input[name="${name}"]`)?.parentElement?.lastChild;
    if (label?.nodeType === globalThis.Node.TEXT_NODE) label.textContent = t(`codeMirror.${key}`);
  }
  search?.querySelector('button[name="close"]')?.setAttribute('aria-label', t('codeMirror.close'));
  const line = getDialog(view, 'cm-goto-line')?.dom;
  const label = line?.querySelector('label')?.firstChild;
  if (label?.nodeType === globalThis.Node.TEXT_NODE) label.textContent = `${t('codeMirror.goToLine')}: `;
  const submit = line?.querySelector('button[type="submit"]');
  if (submit) submit.textContent = t('codeMirror.go');
  line?.querySelector('.cm-dialog-close')?.setAttribute('aria-label', t('codeMirror.close'));
}
