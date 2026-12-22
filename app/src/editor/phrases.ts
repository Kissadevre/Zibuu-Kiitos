import { i18n } from '../i18n';
export function editorPhrases() {
  const t = i18n.global.t;
  return {
    'Find': t('codeMirror.find'), 'Replace': t('codeMirror.replaceTitle'), 'Replace all': t('codeMirror.replaceAllTitle'),
    'replace': t('codeMirror.replace'), 'replace all': t('codeMirror.replaceAll'), 'next': t('codeMirror.next'), 'previous': t('codeMirror.previous'),
    'all': t('codeMirror.all'), 'match case': t('codeMirror.matchCase'), 'regexp': t('codeMirror.regexp'),
    'by word': t('codeMirror.byWord'), 'close': t('codeMirror.close'), 'Go to line': t('codeMirror.goToLine'), 'go': t('codeMirror.go'),
    'Fold line': t('codeMirror.fold'), 'Unfold line': t('codeMirror.unfold'),
    'No diagnostics': t('codeMirror.noDiagnostics'), 'Control character': t('codeMirror.controlCharacter'),
  };
}
