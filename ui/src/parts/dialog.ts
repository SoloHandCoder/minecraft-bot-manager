import { button, type Child, form, h } from "../dom";

/** Opens a dialog that removes itself once closed. */
export function openDialog(title: string, ...content: Child[]): HTMLDialogElement {
  const dialog = h("dialog", { "aria-label": title }, h("h1", {}, title), ...content);
  dialog.addEventListener("close", () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
  return dialog;
}

interface FormDialog {
  title: string;
  fields: Child[];
  submit: HTMLButtonElement;
  /** Whatever this throws is shown in the dialog, which then stays open. */
  work: () => Promise<unknown>;
}

export function formDialog({ title, fields, submit, work }: FormDialog): HTMLDialogElement {
  const error = h("p", { class: "problem", role: "alert", hidden: true });
  const dialog = openDialog(
    title,
    form(
      { class: "fields" },
      submit,
      async () => {
        error.hidden = true;
        try {
          await work();
          dialog.close();
        } catch (e) {
          error.textContent = String(e);
          error.hidden = false;
        }
      },
      ...fields,
      error,
      h("div", { class: "actions" }, button("Cancel", () => dialog.close()), submit),
    ),
  );
  return dialog;
}

/** Asks before something that can't be undone. */
export function confirmDialog(title: string, body: string, action: string): Promise<boolean> {
  return new Promise((resolve) => {
    let answer = false;
    const yes = () => {
      answer = true;
      dialog.close();
    };
    const dialog = openDialog(
      title,
      h("p", {}, body),
      h(
        "div",
        { class: "actions" },
        button("Cancel", () => dialog.close(), { autofocus: true }),
        button(action, yes, { class: "danger" }),
      ),
    );
    dialog.addEventListener("close", () => resolve(answer));
  });
}
