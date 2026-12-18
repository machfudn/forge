<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import { localizeBackendError } from "../utils/errorLocalization";
  import { pathBaseName } from "../utils/path";
  import type { BranchCarryMode, BranchSwitchOutcome, BranchSwitchPreview } from "../types/git";

  interface Props {
    open: boolean;
    repo: string;
    preview: BranchSwitchPreview | null;
    conflictOutcome?: BranchSwitchOutcome | null;
    onClose: () => void;
    onCarry: (mode: BranchCarryMode) => Promise<void>;
    onResolveConflicts?: () => void;
    onRollback?: (sourceBranch: string, stashRef: string | null) => Promise<void>;
    onOpenWorktree?: (preview: BranchSwitchPreview) => void;
  }

  let {
    open,
    repo,
    preview,
    conflictOutcome = null,
    onClose,
    onCarry,
    onResolveConflicts,
    onRollback,
    onOpenWorktree,
  }: Props = $props();

  let isCarrying = $state(false);
  let isRollingBack = $state(false);
  let carryError = $state("");
  let selectedMode = $state<BranchCarryMode>("both");
  let showDirtyList = $state(false);
  let showCommitList = $state(false);
  let dialogEl = $state<HTMLDivElement | null>(null);
  let prevFocus: HTMLElement | null = null;

  const dirtyFiles = $derived(preview?.dirty_files ?? []);
  const localCommits = $derived(preview?.local_commits ?? []);
  const overlappingFiles = $derived(preview?.overlapping_files ?? []);
  const hasDirty = $derived(dirtyFiles.length > 0);
  const hasCommits = $derived(localCommits.length > 0);
  const MAX_DIRTY_ROWS = 20;
  const MAX_COMMIT_ROWS = 20;
  const MAX_OVERLAP_ROWS = 10;
  const dirtyVisible = $derived(dirtyFiles.slice(0, MAX_DIRTY_ROWS));
  const commitVisible = $derived(localCommits.slice(0, MAX_COMMIT_ROWS));
  const overlapVisible = $derived(overlappingFiles.slice(0, MAX_OVERLAP_ROWS));

  $effect(() => {
    if (open) {
      carryError = "";
      isRollingBack = false;
      showDirtyList = false;
      showCommitList = false;
      selectedMode =
        hasDirty && hasCommits ? "both" : hasDirty ? "files_only" : "neither";
    }
  });

  $effect(() => {
    if (!open) return;
    prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const raf = requestAnimationFrame(() => {
      const target =
        dialogEl?.querySelector<HTMLInputElement>('input[name="carry-mode"]:checked') ??
        dialogEl?.querySelector<HTMLInputElement>('input[name="carry-mode"]') ??
        dialogEl;
      target?.focus();
    });
    return () => {
      cancelAnimationFrame(raf);
      prevFocus?.focus();
    };
  });

  interface CarryOption {
    mode: BranchCarryMode;
    label: string;
    desc: string;
    badge?: "recommended" | "risk";
  }

  const hasOverlap = $derived(overlappingFiles.length > 0);
  const inConflictRecovery = $derived(Boolean(conflictOutcome?.has_conflicts));
  const conflictedFiles = $derived(conflictOutcome?.conflicted_files ?? []);

  const carryOptions = $derived.by<CarryOption[]>(() => {
    const source = preview?.source_branch ?? "";
    const target = preview?.target_branch ?? "";
    const neitherDirty: CarryOption = {
      mode: "neither",
      label: t("branchSwitch.carryNeitherDirty"),
      desc: t("branchSwitch.carryNeitherDescDirty", { source }),
      badge: hasOverlap ? "recommended" : undefined,
    };
    const neitherClean: CarryOption = {
      mode: "neither",
      label: t("branchSwitch.carryNeither"),
      desc: t("branchSwitch.carryNeitherDesc", { source }),
      badge: hasOverlap ? "recommended" : undefined,
    };
    if (hasDirty && hasCommits) {
      return [
        {
          mode: "both",
          label: t("branchSwitch.carryBoth"),
          desc: t("branchSwitch.carryBothDesc"),
          badge: hasOverlap ? "risk" : "recommended",
        },
        {
          mode: "files_only",
          label: t("branchSwitch.carryFilesOnly"),
          desc: t("branchSwitch.carryFilesOnlyDesc", { source }),
          badge: hasOverlap ? "risk" : undefined,
        },
        {
          mode: "commits_only",
          label: t("branchSwitch.carryCommitsOnly"),
          desc: t("branchSwitch.carryCommitsOnlyDesc", { target }),
          badge: hasOverlap ? "risk" : undefined,
        },
        neitherDirty,
      ];
    }
    if (hasDirty) {
      return [
        {
          mode: "files_only",
          label: t("branchSwitch.carryFilesOnly"),
          desc: t("branchSwitch.carryFilesOnlyDesc", { source }),
          badge: hasOverlap ? "risk" : "recommended",
        },
        neitherDirty,
        {
          mode: "direct",
          label: t("branchSwitch.carryDirect"),
          desc: t("branchSwitch.carryDirectDesc"),
          badge: hasOverlap ? "risk" : undefined,
        },
      ];
    }
    if (hasCommits) {
      return [
        {
          mode: "commits_only",
          label: t("branchSwitch.carryCommitsOnly"),
          desc: t("branchSwitch.carryCommitsOnlyDesc", { target }),
          badge: hasOverlap ? "risk" : "recommended",
        },
        neitherClean,
      ];
    }
    return [];
  });

  const confirmLabel = $derived(
    selectedMode === "both"
      ? t("branchSwitch.carryBoth")
      : selectedMode === "files_only"
        ? t("branchSwitch.carryFilesOnly")
        : selectedMode === "commits_only"
          ? t("branchSwitch.carryCommitsOnly")
          : selectedMode === "direct"
            ? t("branchSwitch.carryDirect")
            : hasDirty
              ? t("branchSwitch.carryNeitherDirty")
              : t("branchSwitch.carryNeither")
  );

  async function handleProceed() {
    if (isCarrying || isRollingBack) return;
    isCarrying = true;
    carryError = "";
    try {
      await onCarry(selectedMode);
    } catch (err) {
      carryError = localizeBackendError(err);
    } finally {
      isCarrying = false;
    }
  }

  async function handleRollback() {
    if (!onRollback || !preview || isRollingBack) return;
    isRollingBack = true;
    carryError = "";
    try {
      await onRollback(preview.source_branch, conflictOutcome?.stash_ref ?? null);
    } catch (err) {
      carryError = localizeBackendError(err);
    } finally {
      isRollingBack = false;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Tab") {
      const focusable = Array.from(
        dialogEl?.querySelectorAll<HTMLElement>("button:not([disabled]), input:not([disabled])") ?? [],
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    } else if (e.key === "Escape") {
      if (!isCarrying) {
        e.stopPropagation();
        onClose();
      }
    } else if (e.key === "Enter" && !e.shiftKey && !e.ctrlKey) {
      if (!isCarrying) {
        e.preventDefault();
        void handleProceed();
      }
    }
  }
</script>

{#if open}
  <div
    class="modal-overlay carry-overlay"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget && !isCarrying) onClose();
    }}
    onkeydown={handleKeyDown}
  >
    <div
      bind:this={dialogEl}
      class="modal-dialog carry-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="carry-title"
      aria-describedby="carry-subtitle"
      tabindex="-1"
    >
      <div class="modal-header carry-header">
        <div class="carry-title-wrap">
          <div class="carry-icon-box">
            <svg
              width="20"
              height="20"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <circle cx="6" cy="6" r="2.5" />
              <circle cx="6" cy="18" r="2.5" />
              <circle cx="18" cy="8" r="2.5" />
              <path d="M6 8.5v7" />
              <path d="M18 10.5c0 4.5-6 3-9.5 5" />
            </svg>
          </div>
          <div>
            <div class="carry-title-row">
              <h2 id="carry-title" class="carry-title">
                {t("branchSwitch.title", {
                  target: preview?.target_branch ?? "",
                  source: preview?.source_branch ?? "",
                })}
              </h2>
              {#if repo}
                <span class="carry-repo-badge">{pathBaseName(repo)}</span>
              {/if}
            </div>
            <p id="carry-subtitle" class="carry-subtitle">
              {t("branchSwitch.subtitle", {
                target: preview?.target_branch ?? "",
                source: preview?.source_branch ?? "",
              })}
            </p>
          </div>
        </div>
        <button
          type="button"
          class="icon-btn compact"
          onclick={onClose}
          disabled={isCarrying}
          aria-label={t("common.closeDialog")}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
            <path d="M3.72 3.72a.75.75 0 0 1 1.06 0L8 6.94l3.22-3.22a.749.749 0 0 1 1.275.326.749.749 0 0 1-.215.734L9.06 8l3.22 3.22a.751.751 0 0 1-1.042-.018.751.751 0 0 1-.018-1.042L6.94 8 3.72 4.78a.75.75 0 0 1 0-1.06Z" />
          </svg>
        </button>
      </div>

      <div class="modal-body carry-body">
        {#if inConflictRecovery}
          <div class="carry-conflict-banner" role="alert">
            <div class="carry-conflict-title">
              {t("branchSwitch.conflictTitle", { target: conflictOutcome?.target_branch ?? preview?.target_branch ?? "" })}
            </div>
            <p class="carry-conflict-desc">
              {t("branchSwitch.conflictDesc", {
                count: conflictedFiles.length,
                source: preview?.source_branch ?? "",
              })}
            </p>
            {#if conflictOutcome?.stash_ref}
              <p class="carry-conflict-stash">
                {t("branchSwitch.conflictStashNote", { ref: conflictOutcome.stash_ref })}
              </p>
            {/if}
            {#if conflictedFiles.length > 0}
              <div class="carry-files-list">
                {#each conflictedFiles as f}
                  <div class="stash-file-row">
                    <code class="carry-file-code" title={f}>{f}</code>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {:else}
          {#if hasDirty}
            <div class="carry-files-card">
              <button
                type="button"
                class="carry-files-header carry-files-toggle"
                onclick={() => (showDirtyList = !showDirtyList)}
                aria-expanded={showDirtyList}
              >
                <span class="carry-files-label">
                  {t("branchSwitch.dirtyFilesLabel", { count: dirtyFiles.length })}
                </span>
                <span class="carry-toggle-hint">{showDirtyList ? "−" : "+"}</span>
              </button>
              {#if showDirtyList}
                <div class="carry-files-list">
                  {#each dirtyVisible as f}
                    <div class="stash-file-row">
                      <code class="carry-file-code" title={f}>{f}</code>
                    </div>
                  {/each}
                  {#if dirtyFiles.length > MAX_DIRTY_ROWS}
                    <div class="stash-file-row carry-more-row">{t("branchSwitch.moreItems", { count: dirtyFiles.length - MAX_DIRTY_ROWS })}</div>
                  {/if}
                </div>
              {/if}
            </div>
          {/if}

          {#if hasCommits}
            <div class="carry-files-card">
              <button
                type="button"
                class="carry-files-header carry-files-toggle"
                onclick={() => (showCommitList = !showCommitList)}
                aria-expanded={showCommitList}
              >
                <span class="carry-files-label">
                  {t("branchSwitch.localCommitsLabel", { count: localCommits.length })}
                </span>
                <span class="carry-toggle-hint">{showCommitList ? "−" : "+"}</span>
              </button>
              {#if showCommitList}
                <div class="carry-files-list">
                  {#each commitVisible as c}
                    <div class="stash-file-row">
                      <code class="carry-commit-sha">{c.short_sha}</code>
                      <span class="carry-commit-summary" title={c.summary}>{c.summary}</span>
                      {#if c.is_merge}
                        <span class="carry-merge-badge">{t("branchSwitch.mergeSkippedBadge")}</span>
                      {/if}
                    </div>
                  {/each}
                  {#if localCommits.length > MAX_COMMIT_ROWS}
                    <div class="stash-file-row carry-more-row">{t("branchSwitch.moreItems", { count: localCommits.length - MAX_COMMIT_ROWS })}</div>
                  {/if}
                </div>
              {/if}
            </div>
          {/if}

          {#if overlappingFiles.length > 0}
            <div class="carry-overlap-banner">
              <p class="carry-overlap-text">
                {t("branchSwitch.overlappingWarning", { count: overlappingFiles.length })}
              </p>
              <div class="carry-files-list">
                {#each overlapVisible as f}
                  <div class="stash-file-row">
                    <code class="carry-file-code" title={f}>{f}</code>
                  </div>
                {/each}
                {#if overlappingFiles.length > MAX_OVERLAP_ROWS}
                  <div class="stash-file-row carry-more-row">{t("branchSwitch.moreItems", { count: overlappingFiles.length - MAX_OVERLAP_ROWS })}</div>
                {/if}
              </div>
            </div>
          {/if}

          <fieldset class="carry-options" disabled={isCarrying} aria-label={t("branchSwitch.optionsLegend", { target: preview?.target_branch ?? "" })}>
            {#each carryOptions as opt}
              <label class="carry-option" class:is-selected={selectedMode === opt.mode} class:is-risk={opt.badge === "risk"}>
                <input
                  type="radio"
                  name="carry-mode"
                  value={opt.mode}
                  bind:group={selectedMode}
                  disabled={isCarrying}
                />
                <span class="carry-option-text">
                  <span class="carry-option-header">
                    <span class="carry-option-label">{opt.label}</span>
                    {#if opt.badge === "recommended"}
                      <span class="carry-badge carry-badge-safe">{t("branchSwitch.badgeRecommended")}</span>
                    {:else if opt.badge === "risk"}
                      <span class="carry-badge carry-badge-risk">{t("branchSwitch.badgeConflictRisk")}</span>
                    {/if}
                  </span>
                  <span class="carry-option-desc">{opt.desc}</span>
                </span>
              </label>
            {/each}
          </fieldset>
        {/if}

        {#if carryError}
          <div class="carry-error" role="alert">
            {carryError}
          </div>
        {/if}
      </div>

      <div class="modal-footer carry-footer">
        {#if inConflictRecovery}
          {#if onRollback && preview}
            <button
              type="button"
              class="btn-secondary btn-sm"
              onclick={handleRollback}
              disabled={isRollingBack}
            >
              {#if isRollingBack}
                <span class="stash-spinner" aria-hidden="true"></span>
                {t("branchSwitch.rollingBackBtn")}
              {:else}
                {t("branchSwitch.rollbackBtn", { source: preview.source_branch })}
              {/if}
            </button>
          {/if}
          <button
            type="button"
            class="btn-primary btn-sm carry-confirm-btn"
            onclick={() => onResolveConflicts?.()}
            disabled={isRollingBack}
          >
            {t("branchSwitch.resolveInEditorBtn")}
          </button>
        {:else}
          {#if onOpenWorktree && preview}
            <button
              type="button"
              class="btn-secondary btn-sm carry-worktree-btn"
              disabled={isCarrying}
              onclick={() => {
                onOpenWorktree?.(preview);
                onClose();
              }}
            >
              {t("branchSwitch.openWorktreeBtn")}
            </button>
          {/if}
          <button
            type="button"
            class="btn-secondary btn-sm"
            onclick={onClose}
            disabled={isCarrying}
          >
            {t("common.cancel")}
          </button>

          <button
            type="button"
            class="btn-primary btn-sm carry-confirm-btn"
            onclick={handleProceed}
            disabled={isCarrying}
          >
            {#if isCarrying}
              <span class="stash-spinner" aria-hidden="true"></span>
              {t("branchSwitch.carryingBtn")}
            {:else}
              {confirmLabel}
            {/if}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .carry-overlay {
    z-index: 110;
  }

  .carry-dialog {
    width: min(760px, calc(100vw - 32px));
    background-color: var(--bg-panel);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg, 8px);
    box-shadow: var(--shadow-xl);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    animation: modalPopIn 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes modalPopIn {
    from {
      opacity: 0;
      transform: scale(0.97) translateY(4px);
    }
    to {
      opacity: 1;
      transform: scale(1) translateY(0);
    }
  }

  .carry-header {
    display: flex;
    flex-wrap: nowrap;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
    padding: 16px 20px 14px;
    border-bottom: 1px solid var(--border-muted);
    background-color: var(--bg-surface);
    flex-shrink: 0;
  }

  .carry-header :global(.icon-btn) {
    flex-shrink: 0;
    align-self: flex-start;
  }

  .carry-title-wrap {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    flex: 1;
    min-width: 0;
  }

  .carry-icon-box {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-md, 6px);
    background-color: var(--warn-bg, rgba(217, 119, 6, 0.12));
    border: 1px solid var(--warn-border, rgba(217, 119, 6, 0.3));
    color: var(--warn-text, #d97706);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .carry-title {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
    overflow-wrap: anywhere;
  }

  .carry-repo-badge {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: var(--radius-sm, 4px);
    background-color: var(--bg-canvas);
    border: 1px solid var(--border-muted);
    color: var(--text-muted);
    font-family: var(--font-mono);
    flex-shrink: 0;
  }

  .carry-subtitle {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .carry-body {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow-y: auto;
    flex: 1 1 auto;
    min-height: 0;
  }

  .carry-files-card {
    padding: 12px 14px;
    border-radius: var(--radius-md, 6px);
    background-color: var(--bg-canvas);
    border: 1px solid var(--border-default);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .carry-files-header {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .carry-files-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .carry-files-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .carry-more-row {
    color: var(--text-muted);
    font-style: italic;
  }

  .carry-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .stash-file-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
    padding: 2px 0;
  }

  .carry-file-code {
    font-family: var(--font-mono);
    color: var(--tok-keyword, #ff7b72);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .carry-commit-sha {
    font-family: var(--font-mono);
    color: var(--text-accent);
    flex-shrink: 0;
  }

  .carry-commit-summary {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-secondary);
  }

  .carry-merge-badge {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: var(--radius-sm, 4px);
    background-color: var(--warn-bg, rgba(217, 119, 6, 0.12));
    border: 1px solid var(--warn-border, rgba(217, 119, 6, 0.3));
    color: var(--warn-text, #d97706);
    flex-shrink: 0;
    margin-left: auto;
  }

  .carry-overlap-banner {
    padding: 12px 14px;
    border-radius: var(--radius-md, 6px);
    background-color: var(--warn-bg, rgba(217, 119, 6, 0.12));
    border: 1px solid var(--warn-border, rgba(217, 119, 6, 0.3));
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .carry-overlap-text {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--warn-text, #d97706);
  }

  .carry-options {
    border: none;
    background-color: transparent;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
    margin: 0;
  }

  .carry-option {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    cursor: pointer;
    padding: 10px 12px;
    border: 1px solid var(--border-default);
    border-radius: var(--radius-md, 6px);
    background-color: var(--bg-surface);
    transition: border-color 0.15s ease, background-color 0.15s ease;
  }

  .carry-option:hover {
    border-color: var(--border-strong);
  }

  .carry-option:has(input:checked) {
    border-color: var(--accent, #ea580c);
    background-color: color-mix(in srgb, var(--accent, #ea580c) 8%, var(--bg-surface));
  }

  @media (max-width: 600px) {
    .carry-options {
      grid-template-columns: 1fr;
    }
  }

  .carry-option input {
    margin-top: 2px;
    flex-shrink: 0;
  }

  .carry-option-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .carry-option-label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .carry-option-desc {
    font-size: 11.5px;
    color: var(--text-muted);
    line-height: 1.4;
  }

  .carry-error {
    font-size: 11.5px;
    color: var(--danger-solid-hover, #f85149);
    padding: 6px 10px;
    background-color: var(--danger-bg);
    border: 1px solid var(--danger-border);
    border-radius: var(--radius-sm, 4px);
  }

  .carry-footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    border-top: 1px solid var(--border-muted);
    padding: 12px 20px;
    background-color: var(--bg-surface);
    flex-shrink: 0;
  }

  .carry-worktree-btn {
    margin-right: auto;
  }

  .carry-confirm-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 168px;
  }

  .stash-spinner {
    width: 12px;
    height: 12px;
    border: 2px solid rgba(255, 255, 255, 0.3);
    border-top-color: #ffffff;
    border-radius: 50%;
    animation: spin 0.6s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .carry-files-toggle {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: transparent;
    border: none;
    cursor: pointer;
    text-align: left;
    color: inherit;
  }

  .carry-toggle-hint {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-muted);
  }

  .carry-option.is-selected {
    border-color: var(--accent, #3b82f6);
    background-color: color-mix(in srgb, var(--accent, #3b82f6) 8%, transparent);
  }

  .carry-option.is-risk.is-selected {
    border-color: var(--warning, #f59e0b);
    background-color: color-mix(in srgb, var(--warning, #f59e0b) 8%, transparent);
  }

  .carry-option-header {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .carry-badge {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: 999px;
    line-height: 1.2;
  }

  .carry-badge-safe {
    background-color: color-mix(in srgb, var(--success, #22c55e) 16%, transparent);
    color: var(--success, #22c55e);
  }

  .carry-badge-risk {
    background-color: color-mix(in srgb, var(--warning, #f59e0b) 16%, transparent);
    color: var(--warning, #f59e0b);
  }

  .carry-conflict-banner {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: 6px;
    border: 1px solid color-mix(in srgb, var(--danger, #ef4444) 45%, transparent);
    background-color: color-mix(in srgb, var(--danger, #ef4444) 8%, transparent);
  }

  .carry-conflict-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--danger, #ef4444);
  }

  .carry-conflict-desc,
  .carry-conflict-stash {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.45;
  }
</style>
