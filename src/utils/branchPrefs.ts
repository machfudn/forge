// Per-repo branch history & favorites, persisted in localStorage.
// Recent key reuses the pre-existing BranchModal store so existing history survives.

const MAX_RECENT = 8;

function recentKey(repo: string): string {
  return `forge-recent-branches:${repo}`;
}

function pinnedKey(repo: string): string {
  return `forge_pinned_branches:${repo}`;
}

function loadList(key: string): string[] {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((x): x is string => typeof x === "string" && x.length > 0);
  } catch {
    return [];
  }
}

function saveList(key: string, list: string[]): void {
  try {
    localStorage.setItem(key, JSON.stringify(list));
  } catch {
    // storage full/unavailable: prefs are best-effort, never throw to UI
  }
}

export function loadRecentBranches(repo: string): string[] {
  if (!repo) return [];
  return loadList(recentKey(repo)).slice(0, MAX_RECENT);
}

export function recordRecentBranch(repo: string, name: string): void {
  const trimmed = name.trim();
  if (!repo || !trimmed) return;
  const next = [trimmed, ...loadRecentBranches(repo).filter((b) => b !== trimmed)].slice(
    0,
    MAX_RECENT
  );
  saveList(recentKey(repo), next);
}

export function loadPinnedBranches(repo: string): string[] {
  if (!repo) return [];
  return loadList(pinnedKey(repo));
}

export function togglePinnedBranch(repo: string, name: string): string[] {
  if (!repo || !name) return loadPinnedBranches(repo);
  const current = loadPinnedBranches(repo);
  const next = current.includes(name)
    ? current.filter((b) => b !== name)
    : [name, ...current];
  saveList(pinnedKey(repo), next);
  return next;
}

export function previousBranch(repo: string, current: string): string | null {
  return loadRecentBranches(repo).find((b) => b !== current) ?? null;
}
