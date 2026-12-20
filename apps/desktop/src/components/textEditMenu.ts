import type { Editor } from "@tiptap/core";
import { ClipboardPaste, Copy, Redo2, Scissors, TextSelect, Undo2 } from "lucide-react";
import { leafText, plainSlice } from "../plainBody";
import type { MenuEntry } from "./ContextMenu";

type TextField = HTMLInputElement | HTMLTextAreaElement;

const TEXT_INPUT_TYPES = new Set([
  "text",
  "search",
  "url",
  "tel",
  "email",
  "number",
  "password",
  "",
]);

export function isTextEditable(el: Element): el is TextField {
  if (el instanceof HTMLTextAreaElement) return true;
  return el instanceof HTMLInputElement && TEXT_INPUT_TYPES.has(el.type);
}

function readSelection(field: TextField): { start: number; end: number } {
  try {
    return { start: field.selectionStart ?? 0, end: field.selectionEnd ?? 0 };
  } catch {
    // number inputs do not expose a selection range
    return { start: 0, end: 0 };
  }
}

function restoreSelection(field: TextField, start: number, end: number) {
  field.focus({ preventScroll: true });
  try {
    field.setSelectionRange(start, end);
  } catch {
    // Not every input type supports selection ranges.
  }
}

/** execCommand is deprecated but still the only way to edit through the field's undo stack. */
function runCommand(command: string, value?: string): boolean {
  try {
    return document.execCommand(command, false, value);
  } catch {
    return false;
  }
}

function queryEnabled(command: string): boolean {
  try {
    return document.queryCommandEnabled(command);
  } catch {
    return true;
  }
}

/**
 * Cut, copy and paste go through the field's own editing commands, so React's
 * onChange fires and the native undo stack keeps working. Clipboard API calls
 * are the fallback where execCommand is refused.
 */
export function buildTextEditMenu(field: TextField): MenuEntry[] {
  const { start, end } = readSelection(field);
  const selected = field.value.slice(start, end);
  const hasSelection = end > start;
  const editable = !field.readOnly && !field.disabled;
  const isPassword = field instanceof HTMLInputElement && field.type === "password";

  return [
    {
      id: "undo",
      label: "Undo",
      icon: Undo2,
      shortcut: "mod+z",
      disabled: !editable || !queryEnabled("undo"),
      onSelect: () => {
        field.focus({ preventScroll: true });
        runCommand("undo");
      },
    },
    {
      id: "redo",
      label: "Redo",
      icon: Redo2,
      shortcut: "mod+shift+z",
      disabled: !editable || !queryEnabled("redo"),
      onSelect: () => {
        field.focus({ preventScroll: true });
        runCommand("redo");
      },
    },
    { kind: "separator", id: "sep-history" },
    {
      id: "cut",
      label: "Cut",
      icon: Scissors,
      shortcut: "mod+x",
      disabled: !editable || !hasSelection || isPassword,
      onSelect: async () => {
        restoreSelection(field, start, end);
        if (!runCommand("cut")) {
          await navigator.clipboard.writeText(selected);
          restoreSelection(field, start, end);
          runCommand("insertText", "");
        }
      },
    },
    {
      id: "copy",
      label: "Copy",
      icon: Copy,
      shortcut: "mod+c",
      disabled: !hasSelection || isPassword,
      onSelect: async () => {
        restoreSelection(field, start, end);
        if (!runCommand("copy")) {
          await navigator.clipboard.writeText(selected);
        }
      },
    },
    {
      id: "paste",
      label: "Paste",
      icon: ClipboardPaste,
      shortcut: "mod+v",
      disabled: !editable,
      onSelect: async () => {
        restoreSelection(field, start, end);
        let text: string;
        try {
          text = await navigator.clipboard.readText();
        } catch {
          // The webview refused clipboard access; the field keeps focus so
          // the keyboard shortcut still works.
          return;
        }
        restoreSelection(field, start, end);
        runCommand("insertText", text);
      },
    },
    { kind: "separator", id: "sep-select" },
    {
      id: "select-all",
      label: "Select all",
      icon: TextSelect,
      shortcut: "mod+a",
      disabled: field.value.length === 0,
      onSelect: () => {
        field.focus({ preventScroll: true });
        field.select();
      },
    },
  ];
}

/**
 * The same Edit menu for the section body editor, through its own commands:
 * Undo and Redo use its history, and pasted text goes in as plain text, one
 * paragraph per line, as a keyboard paste does.
 */
export function buildBodyEditMenu(editor: Editor): MenuEntry[] {
  const { from, to, empty } = editor.state.selection;
  const selected = editor.state.doc.textBetween(from, to, "\n", leafText);
  const editable = editor.isEditable;
  const restore = () =>
    editor.chain().focus(undefined, { scrollIntoView: false }).setTextSelection({ from, to }).run();

  return [
    {
      id: "undo",
      label: "Undo",
      icon: Undo2,
      shortcut: "mod+z",
      disabled: !editable || !editor.can().undo(),
      onSelect: () => {
        editor.chain().focus().undo().run();
      },
    },
    {
      id: "redo",
      label: "Redo",
      icon: Redo2,
      shortcut: "mod+shift+z",
      disabled: !editable || !editor.can().redo(),
      onSelect: () => {
        editor.chain().focus().redo().run();
      },
    },
    { kind: "separator", id: "sep-history" },
    {
      id: "cut",
      label: "Cut",
      icon: Scissors,
      shortcut: "mod+x",
      disabled: !editable || empty,
      onSelect: async () => {
        restore();
        if (!runCommand("cut")) {
          await navigator.clipboard.writeText(selected);
          restore();
          editor.commands.deleteSelection();
        }
      },
    },
    {
      id: "copy",
      label: "Copy",
      icon: Copy,
      shortcut: "mod+c",
      disabled: empty,
      onSelect: async () => {
        restore();
        if (!runCommand("copy")) {
          await navigator.clipboard.writeText(selected);
        }
      },
    },
    {
      id: "paste",
      label: "Paste",
      icon: ClipboardPaste,
      shortcut: "mod+v",
      disabled: !editable,
      onSelect: async () => {
        restore();
        let text: string;
        try {
          text = await navigator.clipboard.readText();
        } catch {
          // The webview refused clipboard access; the editor keeps focus so
          // the keyboard shortcut still works.
          return;
        }
        restore();
        const { state, view } = editor;
        view.dispatch(state.tr.replaceSelection(plainSlice(state.schema, text)).scrollIntoView());
      },
    },
    { kind: "separator", id: "sep-select" },
    {
      id: "select-all",
      label: "Select all",
      icon: TextSelect,
      shortcut: "mod+a",
      disabled: editor.state.doc.textContent.length === 0,
      onSelect: () => {
        editor.chain().focus().selectAll().run();
      },
    },
  ];
}

export function buildSelectionCopyMenu(text: string): MenuEntry[] {
  return [
    {
      id: "copy-selection",
      label: "Copy",
      icon: Copy,
      shortcut: "mod+c",
      onSelect: async () => {
        try {
          await navigator.clipboard.writeText(text);
        } catch {
          runCommand("copy");
        }
      },
    },
  ];
}
