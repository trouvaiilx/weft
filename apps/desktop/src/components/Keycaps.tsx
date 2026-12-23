import { Fragment } from "react";
import { shortcutKeys } from "./ContextMenu";

/** A shortcut as the keys to press, each in a cap of its own. */
export function Keycaps({ keys }: { keys: string }) {
  return (
    <span className="keycaps">
      {shortcutKeys(keys).map((key, index) => (
        <Fragment key={index}>
          {/* Read out and copied as separate words. */}
          {index > 0 && " "}
          <kbd className="keycap">{key}</kbd>
        </Fragment>
      ))}
    </span>
  );
}
