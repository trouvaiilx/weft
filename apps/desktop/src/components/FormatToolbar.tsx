import { useRef, useState, type KeyboardEvent } from "react";
import { useEditorState, type Editor } from "@tiptap/react";
import {
  Bold,
  Code,
  Heading1,
  Heading2,
  Heading3,
  Italic,
  Link,
  List,
  ListIndentDecrease,
  ListIndentIncrease,
  ListOrdered,
  Pilcrow,
  Strikethrough,
  Table,
  TableProperties,
  TextQuote,
  type LucideIcon,
} from "lucide-react";
import { usePaneDomId } from "../panes/paneDom";
import { FORMAT_SHORTCUTS } from "../shortcuts";
import { insertTable } from "../tables";
import { ariaShortcut, formatShortcut, useContextMenu, type MenuEntry } from "./ContextMenu";
import { buildTableMenu } from "./tableMenu";

/**
 * The section body's formatting toolbar (Stage 6e, `FR-035`, `UC-040`): block
 * style, inline formats, link, lists, quote, list nesting and tables. One tab
 * stop; the arrow keys, Home and End move between buttons (WAI-ARIA toolbar).
 * Buttons keep the editor's selection: they act on mouse down without taking
 * focus, and report their state with `aria-pressed`.
 */

interface ToolbarButton {
  id: string;
  label: string;
  /** Keys as the app's menus write them ("mod" is Ctrl, or ⌘ on macOS). */
  keys?: string;
  icon: LucideIcon;
  pressed?: boolean;
  disabled?: boolean;
  /** What the button does; one with a `menu` opens that instead. */
  run?: () => void;
  menu?: () => MenuEntry[];
}

export interface FormatToolbarProps {
  editor: Editor;
  /** Opens the link editor for the selection. */
  onEditLink: () => void;
  linkEditorOpen: boolean;
}

export function FormatToolbar({ editor, onEditLink, linkEditorOpen }: FormatToolbarProps) {
  const domId = usePaneDomId();
  const { openMenu, openOwner } = useContextMenu();
  const state = useEditorState({
    editor,
    selector: ({ editor: e }) => ({
      paragraph: e.isActive("paragraph"),
      h1: e.isActive("heading", { level: 1 }),
      h2: e.isActive("heading", { level: 2 }),
      h3: e.isActive("heading", { level: 3 }),
      bold: e.isActive("bold"),
      italic: e.isActive("italic"),
      strike: e.isActive("strike"),
      code: e.isActive("code"),
      link: e.isActive("link"),
      bulletList: e.isActive("bulletList"),
      orderedList: e.isActive("orderedList"),
      blockquote: e.isActive("blockquote"),
      // A quote cannot hold the first line of a list item on its own.
      canQuote: e.can().toggleBlockquote(),
      canIndent: e.can().sinkListItem("listItem"),
      canOutdent: e.can().liftListItem("listItem"),
      inTable: e.isActive("table"),
    }),
  });

  const chain = () => editor.chain().focus(undefined, { scrollIntoView: false });

  const groups: ToolbarButton[][] = [
    [
      {
        id: "paragraph",
        label: "Paragraph",
        keys: FORMAT_SHORTCUTS.paragraph,
        icon: Pilcrow,
        pressed: state.paragraph,
        run: () => chain().setParagraph().run(),
      },
      ...([1, 2, 3] as const).map((level) => ({
        id: `h${level}`,
        label: `Heading ${level}`,
        keys: FORMAT_SHORTCUTS[`h${level}`],
        icon: [Heading1, Heading2, Heading3][level - 1],
        pressed: state[`h${level}`],
        run: () => chain().toggleHeading({ level }).run(),
      })),
    ],
    [
      { id: "bold", label: "Bold", keys: FORMAT_SHORTCUTS.bold, icon: Bold, pressed: state.bold, run: () => chain().toggleBold().run() },
      {
        id: "italic",
        label: "Italic",
        keys: FORMAT_SHORTCUTS.italic,
        icon: Italic,
        pressed: state.italic,
        run: () => chain().toggleItalic().run(),
      },
      {
        id: "strike",
        label: "Strikethrough",
        keys: FORMAT_SHORTCUTS.strike,
        icon: Strikethrough,
        pressed: state.strike,
        run: () => chain().toggleStrike().run(),
      },
      { id: "code", label: "Code", keys: FORMAT_SHORTCUTS.code, icon: Code, pressed: state.code, run: () => chain().toggleCode().run() },
      {
        id: "link",
        label: "Link",
        keys: FORMAT_SHORTCUTS.link,
        icon: Link,
        pressed: state.link || linkEditorOpen,
        run: onEditLink,
      },
    ],
    [
      {
        id: "bulletList",
        label: "Bulleted list",
        keys: FORMAT_SHORTCUTS.bulletList,
        icon: List,
        pressed: state.bulletList,
        run: () => chain().toggleBulletList().run(),
      },
      {
        id: "orderedList",
        label: "Numbered list",
        keys: FORMAT_SHORTCUTS.orderedList,
        icon: ListOrdered,
        pressed: state.orderedList,
        run: () => chain().toggleOrderedList().run(),
      },
      {
        id: "blockquote",
        label: "Quote",
        keys: FORMAT_SHORTCUTS.blockquote,
        icon: TextQuote,
        pressed: state.blockquote,
        disabled: !state.canQuote,
        run: () => chain().toggleBlockquote().run(),
      },
    ],
    [
      {
        id: "outdent",
        label: "Outdent",
        keys: FORMAT_SHORTCUTS.outdent,
        icon: ListIndentDecrease,
        disabled: !state.canOutdent,
        run: () => chain().liftListItem("listItem").run(),
      },
      {
        id: "indent",
        label: "Indent",
        keys: FORMAT_SHORTCUTS.indent,
        icon: ListIndentIncrease,
        disabled: !state.canIndent,
        run: () => chain().sinkListItem("listItem").run(),
      },
    ],
    [
      state.inTable
        ? {
            id: "table",
            label: "Table",
            icon: TableProperties,
            menu: () => buildTableMenu(editor),
          }
        : { id: "table", label: "Insert table", icon: Table, run: () => insertTable(editor) },
    ],
  ];

  const buttons = groups.flat();
  const [focusId, setFocusId] = useState(buttons[0].id);
  const refs = useRef(new Map<string, HTMLButtonElement>());
  // The tab stop stays on an enabled button.
  const tabStop = buttons.find((b) => b.id === focusId && !b.disabled) ?? buttons.find((b) => !b.disabled)!;

  function moveFocus(event: KeyboardEvent<HTMLDivElement>) {
    const enabled = buttons.filter((b) => !b.disabled);
    const at = enabled.findIndex((b) => b.id === tabStop.id);
    let next: ToolbarButton | undefined;
    if (event.key === "ArrowRight") next = enabled[(at + 1) % enabled.length];
    else if (event.key === "ArrowLeft") next = enabled[(at - 1 + enabled.length) % enabled.length];
    else if (event.key === "Home") next = enabled[0];
    else if (event.key === "End") next = enabled[enabled.length - 1];
    if (!next) return;
    event.preventDefault();
    setFocusId(next.id);
    refs.current.get(next.id)?.focus();
  }

  return (
    <div
      className="format-toolbar"
      role="toolbar"
      aria-label="Formatting"
      aria-controls={domId("node-body-editor")}
      onKeyDown={moveFocus}
    >
      {groups.map((group) => (
        <div key={group[0].id} className="format-toolbar-group">
          {/* Every group leads with a divider; the one at the start of each line is clipped away. */}
          <span className="editor-toolbar-divider" aria-hidden="true" />
          {group.map((button) => {
            const Icon = button.icon;
            const shortcut = button.keys ? formatShortcut(button.keys) : undefined;
            const menuOwner = button.menu && `format:${domId(button.id)}`;
            return (
              <button
                key={button.id}
                ref={(element) => {
                  if (element) refs.current.set(button.id, element);
                  else refs.current.delete(button.id);
                }}
                type="button"
                className="icon-btn icon-btn--square format-toolbar-button"
                aria-label={button.label}
                aria-keyshortcuts={button.keys ? ariaShortcut(button.keys) : undefined}
                aria-pressed={button.pressed === undefined ? undefined : button.pressed}
                aria-haspopup={button.menu ? "menu" : undefined}
                aria-expanded={menuOwner ? openOwner === menuOwner : undefined}
                data-tooltip={button.label}
                data-tooltip-keys={shortcut}
                disabled={button.disabled}
                tabIndex={button.id === tabStop.id ? 0 : -1}
                // Act on mouse down so the editor keeps its selection and focus.
                onMouseDown={(event) => {
                  event.preventDefault();
                  if (event.button !== 0 || button.disabled || !button.run) return;
                  setFocusId(button.id);
                  button.run();
                }}
                onClick={(event) => {
                  if (button.menu) {
                    setFocusId(button.id);
                    openMenu({
                      label: button.label,
                      items: button.menu(),
                      anchor: event.currentTarget,
                      owner: menuOwner,
                      // After a click the text goes on; after a key press the toolbar does.
                      returnFocus: event.detail === 0 ? event.currentTarget : () => editor.view.focus(),
                    });
                    return;
                  }
                  // Keyboard activation (Enter or Space); mouse clicks ran on mouse down.
                  if (event.detail !== 0) return;
                  setFocusId(button.id);
                  button.run?.();
                }}
                onFocus={() => setFocusId(button.id)}
              >
                <Icon size={16} aria-hidden="true" />
              </button>
            );
          })}
        </div>
      ))}
    </div>
  );
}
