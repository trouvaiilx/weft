import { firstName } from "../live/identity";

/**
 * The home page's greeting: by the clock on this computer, sometimes by the
 * day. `{name}` lines are for people we can call by name; the rest is what the
 * same thought sounds like without one.
 */

type Line = [withName: string, without: string];

const ANY_TIME: Line[] = [
  ["What's up next, {name}?", "What's up next?"],
  ["What are we writing, {name}?", "What are we writing?"],
  ["Ready when you are, {name}", "Ready when you are"],
  ["Where to, {name}?", "Where to?"],
];

const BY_TIME: Array<{ from: number; lines: Line[] }> = [
  {
    from: 5,
    lines: [
      ["You're up early, {name}", "Up early"],
      ["Early start, {name}?", "Early start?"],
    ],
  },
  {
    from: 8,
    lines: [
      ["Good morning, {name}", "Good morning"],
      ["What's first today, {name}?", "What's first today?"],
    ],
  },
  {
    from: 12,
    lines: [
      ["Good afternoon, {name}", "Good afternoon"],
      ["How's the day going, {name}?", "How's the day going?"],
    ],
  },
  {
    from: 17,
    lines: [
      ["Good evening, {name}", "Good evening"],
      ["One more section, {name}?", "One more section?"],
    ],
  },
  {
    from: 22,
    lines: [
      ["Still up, {name}?", "Still up?"],
      ["Quiet hours, {name}", "Quiet hours"],
    ],
  },
];

/** By `Date.getDay()`; days with nothing to say are left out. */
const BY_DAY: Record<number, Line[]> = {
  0: [["Easy Sunday, {name}?", "Easy Sunday?"]],
  1: [["New week, {name}", "New week"]],
  5: [["Happy Friday, {name}", "Happy Friday"]],
  6: [["Happy Saturday, {name}", "Happy Saturday"]],
};

/** What fits this moment. Small hours belong to the evening before. */
function linesFor(now: Date): Line[] {
  const hour = now.getHours();
  const period = BY_TIME.filter(({ from }) => from <= hour).pop() ?? BY_TIME[BY_TIME.length - 1];
  const day = hour >= 5 && hour < 22 ? (BY_DAY[now.getDay()] ?? []) : [];
  return [...period.lines, ...day, ...ANY_TIME];
}

/**
 * One greeting. `pick` (0 to 1) chooses among those that fit, so a page keeps
 * its greeting for as long as it keeps its number and the time of day.
 */
export function greetingFor(
  displayName: string | null,
  now: Date,
  pick: number,
  firstVisit = false
): string {
  const name = displayName?.trim() ? firstName(displayName) : null;
  const lines: Line[] = firstVisit
    ? [["Welcome to Weft, {name}", "Welcome to Weft"]]
    : linesFor(now);
  const [withName, without] = lines[Math.min(lines.length - 1, Math.floor(pick * lines.length))];
  // A function, so a name with `$&` in it is only a name.
  return name ? withName.replace("{name}", () => name) : without;
}
