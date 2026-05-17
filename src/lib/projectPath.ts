/**
 * Claude Code worktrees live under `<project-root>/.claude/worktrees/<name>`.
 * `splitProject` returns the project root and (optional) worktree name so the
 * UI can render them as separate semantic pieces.
 */

const MARKER = "/.claude/worktrees/";

export type SplitProject = { root: string; worktree: string | null };

export function splitProject(p: string | null | undefined): SplitProject {
  if (!p) return { root: "-", worktree: null };
  const idx = p.indexOf(MARKER);
  if (idx < 0) return { root: p, worktree: null };
  return { root: p.slice(0, idx), worktree: p.slice(idx + MARKER.length) };
}

/** Last path segment — useful when only space for the project's basename. */
export function basename(p: string): string {
  const i = p.lastIndexOf("/");
  return i >= 0 ? p.slice(i + 1) || p : p;
}
