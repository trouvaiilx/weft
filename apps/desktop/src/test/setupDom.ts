/**
 * jsdom has no layout, but ProseMirror measures text through Range and
 * `elementFromPoint` (to scroll the selection into view and to read the caret
 * position). These stand-ins report empty boxes so the editor runs in tests.
 */
const emptyRect = (): DOMRect =>
  ({ x: 0, y: 0, width: 0, height: 0, top: 0, right: 0, bottom: 0, left: 0, toJSON: () => ({}) }) as DOMRect;

if (typeof Range !== "undefined") {
  if (!Range.prototype.getBoundingClientRect) {
    Range.prototype.getBoundingClientRect = emptyRect;
  }
  if (!Range.prototype.getClientRects) {
    Range.prototype.getClientRects = () =>
      Object.assign([] as DOMRect[], { item: () => null }) as unknown as DOMRectList;
  }
}

if (typeof document !== "undefined" && !document.elementFromPoint) {
  document.elementFromPoint = () => null;
}
