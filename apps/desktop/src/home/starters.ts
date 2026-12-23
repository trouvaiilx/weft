import { ClipboardList, FileText, Milestone, NotebookPen, type LucideIcon } from "lucide-react";

/**
 * What a new document starts with: a few empty top-level sections to write in,
 * made like any others and just as easy to rename or remove.
 */
export interface Starter {
  id: string;
  label: string;
  icon: LucideIcon;
  sections: readonly string[];
}

export const STARTERS: readonly Starter[] = [
  { id: "blank", label: "Blank", icon: FileText, sections: [] },
  {
    id: "meeting",
    label: "Meeting notes",
    icon: ClipboardList,
    sections: ["Agenda", "Discussion", "Decisions", "Next steps"],
  },
  {
    id: "plan",
    label: "Project plan",
    icon: Milestone,
    sections: ["Goal", "Scope", "Milestones", "Risks", "Open questions"],
  },
  {
    id: "report",
    label: "Report",
    icon: NotebookPen,
    sections: ["Summary", "Background", "Findings", "Recommendations"],
  },
];
