import { useEffect, useId, useRef, useState, type FormEvent } from "react";
import type { Editor } from "@tiptap/react";
import { linkProblem, openLink } from "../links";

/**
 * The link editor (Stage 6e, `FR-035`, `UC-041`, `AC-050`): a small non-modal
 * dialog under the formatting toolbar, opened with the Link button or
 * `Mod+K`. It accepts only web (`http`, `https`) and email (`mailto`)
 * addresses, can open or remove the link under the caret, and returns focus
 * to the text when it closes.
 */

export interface LinkEditorProps {
  editor: Editor;
  onClose: () => void;
}

export function LinkEditor({ editor, onClose }: LinkEditorProps) {
  const inputId = useId();
  const errorId = useId();
  const rootRef = useRef<HTMLFormElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const existing = editor.isActive("link") ? String(editor.getAttributes("link").href ?? "") : "";
  const [target, setTarget] = useState(existing);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, []);

  // A press anywhere outside closes it, keeping the text as it was.
  useEffect(() => {
    function handlePointerDown(event: PointerEvent) {
      if (rootRef.current && !rootRef.current.contains(event.target as Node)) onClose();
    }
    document.addEventListener("pointerdown", handlePointerDown, true);
    return () => document.removeEventListener("pointerdown", handlePointerDown, true);
  }, [onClose]);

  function backToText() {
    onClose();
    // The view's own focus is immediate (TipTap's focus command waits a frame).
    editor.view.focus();
  }

  function apply(event: FormEvent) {
    event.preventDefault();
    const trimmed = target.trim();
    const why = linkProblem(trimmed);
    if (why) {
      setProblem(why);
      inputRef.current?.focus();
      return;
    }
    const chain = editor.chain().focus(undefined, { scrollIntoView: false });
    if (editor.isActive("link")) {
      chain.extendMarkRange("link").setLink({ href: trimmed }).run();
    } else if (editor.state.selection.empty) {
      // Nothing selected: the address itself becomes the linked text.
      chain
        .insertContent({ type: "text", text: trimmed, marks: [{ type: "link", attrs: { href: trimmed } }] })
        .unsetMark("link")
        .run();
    } else {
      chain.setLink({ href: trimmed }).run();
    }
    onClose();
  }

  function remove() {
    editor.chain().focus(undefined, { scrollIntoView: false }).extendMarkRange("link").unsetLink().run();
    onClose();
  }

  return (
    <form
      ref={rootRef}
      className="link-editor"
      role="dialog"
      aria-label="Edit link"
      onSubmit={apply}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          backToText();
        }
      }}
    >
      <label className="link-editor-label" htmlFor={inputId}>
        Link address
      </label>
      <input
        ref={inputRef}
        id={inputId}
        className="field-input link-editor-input"
        type="text"
        inputMode="url"
        autoComplete="off"
        spellCheck={false}
        placeholder="https://"
        value={target}
        aria-invalid={problem ? true : undefined}
        aria-describedby={problem ? errorId : undefined}
        onChange={(event) => {
          setTarget(event.target.value);
          setProblem(null);
        }}
      />
      {problem && (
        <p id={errorId} className="link-editor-error" role="alert">
          {problem}
        </p>
      )}
      <div className="link-editor-actions">
        {existing && (
          <>
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => void openLink(existing)}>
              Open
            </button>
            <button type="button" className="btn btn-danger-ghost btn-sm" onClick={remove}>
              Remove link
            </button>
          </>
        )}
        <span className="link-editor-spacer" />
        <button type="button" className="btn btn-ghost btn-sm" onClick={backToText}>
          Cancel
        </button>
        <button type="submit" className="btn btn-primary btn-sm">
          Apply
        </button>
      </div>
    </form>
  );
}
