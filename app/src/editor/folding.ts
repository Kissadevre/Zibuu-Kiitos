import type { EditorState } from '@codemirror/state';

/** Indentation folding for legacy stream grammars, which have no syntax-tree folds. */
export function indentationFold(state: EditorState, lineStart: number, lineEnd: number) {
  const first = state.doc.lineAt(lineStart);
  if (!first.text.trim()) return null;
  const indent = (text: string) => text.match(/^\s*/)?.[0].replace(/\t/g, '    ').length || 0;
  const base = indent(first.text);
  let end = lineEnd;
  for (let n = first.number + 1; n <= state.doc.lines; n++) {
    const line = state.doc.line(n);
    if (!line.text.trim()) continue;
    if (indent(line.text) <= base) break;
    end = line.to;
  }
  return end > lineEnd ? { from: lineEnd, to: end } : null;
}
