import { ArrowRight } from "lucide-react";
import type { ClashChoice, ClashKind, ClashVersion, TextClash } from "../types/ipc";
import { contributorSummary } from "./contributors";

const TITLES: Record<ClashKind, string> = {
  same: "The same change, twice",
  number: "Different numbers",
  punctuation: "Different punctuation",
  wording: "Different words",
  removed: "Removed by one, changed by another",
  meaning: "Does this still say what you mean?",
};

interface Option {
  choice: ClashChoice;
  text: string;
  /** Who wrote it, or what it is. */
  source: string;
  action: string;
}

function versionSource(version: ClashVersion): string {
  return version.is_own && version.contributors.length === 1
    ? "You"
    : contributorSummary(version.contributors);
}

function optionsFor(clash: TextClash): Option[] {
  const versions = clash.versions.map((version, index): Option => {
    const text = version.text.trim();
    return {
      choice: { Version: index },
      text,
      source: versionSource(version),
      action: text === "" ? "Remove" : clash.kind === "same" ? "Keep one" : "Keep",
    };
  });
  if (clash.both === undefined) return versions;
  const both = clash.both.trim();
  return clash.kind === "meaning"
    ? [{ choice: "Both", text: both, source: "As it is now", action: "Keep" }, ...versions]
    : [...versions, { choice: "Both", text: both, source: "Both", action: "Keep both" }];
}

function Clash({
  clash,
  disabled,
  onSettle,
}: {
  clash: TextClash;
  disabled: boolean;
  onSettle: (choice: ClashChoice) => void;
}) {
  const before = clash.before.trim();
  const now = clash.now.trim();
  return (
    <li className="digest-clash">
      <p className="digest-clash-title">{TITLES[clash.kind]}</p>
      {/* For a sentence to check, what it says now is the first thing to keep. */}
      {clash.kind !== "meaning" && (
        <p className="digest-trail">
          {before && (
            <>
              <span className="digest-trail-old">
                <span className="sr-only">Before: </span>
                {before}
              </span>
              <ArrowRight size={12} aria-hidden="true" className="digest-trail-arrow" />
            </>
          )}
          <span className="digest-trail-new">
            <span className="sr-only">Now: </span>
            {now || "(nothing)"}
          </span>
        </p>
      )}
      <ul className="digest-clash-options" aria-label="Versions to choose from">
        {optionsFor(clash).map((option) => (
          <li key={JSON.stringify(option.choice)} className="digest-clash-option">
            <div className="digest-clash-version">
              {option.text && <p className="digest-excerpt-text">{option.text}</p>}
              <span className="digest-clash-source">
                {option.text ? option.source : `Removed by ${option.source}`}
              </span>
            </div>
            <button
              type="button"
              className="btn btn-sm"
              aria-label={option.text ? `${option.action}: ${option.text}` : undefined}
              disabled={disabled}
              onClick={() => onSettle(option.choice)}
            >
              {option.action}
            </button>
          </li>
        ))}
      </ul>
    </li>
  );
}

/** Words that several people changed at once, each with its versions to choose from (`FR-054`). */
export function ClashList({
  clashes,
  disabled,
  onSettle,
}: {
  clashes: TextClash[];
  disabled: boolean;
  onSettle: (clash: TextClash, choice: ClashChoice) => void;
}) {
  return (
    <ul className="digest-clashes" aria-label="Words to choose">
      {clashes.map((clash) => (
        <Clash
          key={clash.id}
          clash={clash}
          disabled={disabled}
          onSettle={(choice) => onSettle(clash, choice)}
        />
      ))}
    </ul>
  );
}
