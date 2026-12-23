import { autocompletion } from "@codemirror/autocomplete";
import { indentWithTab } from "@codemirror/commands";
import { EditorState, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, keymap } from "@codemirror/view";
import { basicSetup, EditorView } from "codemirror";
import { complete, language } from "../language";

const setMistake = StateEffect.define<number | null>();
const mistakeLine = Decoration.line({ class: "cm-mistake" });

/** Marks the line that has a mistake. */
const mistakes = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, change) {
    marks = marks.map(change.changes);
    for (const effect of change.effects) {
      if (!effect.is(setMistake)) continue;
      const { doc } = change.state;
      const ok = effect.value !== null && effect.value >= 1 && effect.value <= doc.lines;
      marks = ok
        ? Decoration.set(mistakeLine.range(doc.line(effect.value as number).from))
        : Decoration.none;
    }
    return marks;
  },
  provide: (field) => EditorView.decorations.from(field),
});

export function scriptEditor(source: string, edited: () => void) {
  const view = new EditorView({
    state: EditorState.create({
      doc: source,
      extensions: [
        basicSetup,
        language,
        mistakes,
        keymap.of([indentWithTab]),
        // Nothing is preselected, so that Enter still starts a new line.
        autocompletion({ override: [complete], selectOnOpen: false }),
        EditorView.theme({}, { dark: true }),
        EditorView.contentAttributes.of({ "aria-label": "Script" }),
        EditorView.updateListener.of((update) => update.docChanged && edited()),
      ],
    }),
  });
  return {
    el: view.dom,
    source: () => view.state.doc.toString(),
    close: () => view.destroy(),
    focus: () => view.focus(),
    markMistake: (line: number | null) => view.dispatch({ effects: setMistake.of(line) }),
    goTo(line: number) {
      const { doc } = view.state;
      const { from } = doc.line(Math.min(Math.max(line, 1), doc.lines));
      view.dispatch({ selection: { anchor: from }, effects: EditorView.scrollIntoView(from, { y: "center" }) });
      view.focus();
    },
  };
}
