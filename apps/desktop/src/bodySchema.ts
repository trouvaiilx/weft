import type { Extensions } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { isAllowedLink } from "./links";
import { tableExtensions } from "./tables";

/**
 * The section body's ProseMirror schema (Stage 6e, ADR-0010 §1): paragraphs,
 * headings 1–3, bulleted and numbered lists that nest, quotes, tables and
 * hard line breaks; bold, italic, strikethrough, inline code and links.
 * Nothing else: no code blocks, rules or underline, which `weft-core` cannot
 * store.
 */
export function bodyExtensions(): Extensions {
  return [
    StarterKit.configure({
      codeBlock: false,
      // `tableExtensions` has one that holds tables.
      document: false,
      horizontalRule: false,
      trailingNode: false,
      underline: false,
      heading: { levels: [1, 2, 3] },
      link: {
        autolink: false,
        linkOnPaste: false,
        openOnClick: false,
        enableClickSelection: false,
        // Links render without target or rel tricks; they never navigate the app window.
        HTMLAttributes: { target: null, rel: "noopener noreferrer nofollow" },
        isAllowedUri: (url) => isAllowedLink(url),
      },
    }),
    ...tableExtensions(),
  ];
}
