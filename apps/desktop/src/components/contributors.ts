import type { ContributorInfo } from "../types/ipc";

/** "Ana", "Ana and Ben", or "Ana and 2 others". */
export function contributorSummary(contributors: ContributorInfo[]): string {
  if (contributors.length === 0) return "";
  const [first, second] = contributors;
  if (contributors.length === 1) return first.display_label;
  if (contributors.length === 2) return `${first.display_label} and ${second.display_label}`;
  return `${first.display_label} and ${contributors.length - 1} others`;
}
