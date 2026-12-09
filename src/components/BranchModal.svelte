<script lang="ts">
  import { onDestroy } from "svelte";
  import type { AheadBehind, BranchInfo, BranchSwitchPreview } from "../types/git";
  import * as gitService from "../services/git";
  import { formatBranchDisplay, t } from "../i18n/index.svelte";
  import {
    copyTextToClipboard,
    openContextMenu,
    type ContextMenuItem,
  } from "../lib/contextMenu.svelte";
  import {
    loadPinnedBranches,
    loadRecentBranches,
    previousBranch as findPreviousBranch,
    togglePinnedBranch,
  } from "../utils/branchPrefs";
  interface Props {
    activeRepo: string;
    currentBranch: string;
    branches: BranchInfo[];
    branchDivergenceMap: Record<string, AheadBehind>;
    isLoadingBranches?: boolean;
    onInspectBranch?: (branchName: string) => void;
    onSwitchBranch: (name: string, opts?: { bypassDialog?: boolean }) => Promise<unknown>;
    hasRemote: boolean;
    hasCommits: boolean;
    initialRenameBranch?: string;
    onClose: () => void;
    onReloadRepo: () => Promise<void>;
    onStatus: (msg: string, isError?: boolean) => void;
    onRequestConfirm: (
      title: string,
      message: string,
      action: () => Promise<void>,
      danger?: boolean
    ) => void;
    onPushError?: (err: string, branch: string) => boolean | Promise<boolean>;
    onOperationError?: (
      err: string,
      operation: string,
      retryAction?: () => Promise<void>
    ) => boolean | Promise<boolean>;
    onCompare?: (baseRef: string, targetRef: string) => void;
  }

  let {
    activeRepo,
    currentBranch,
    branches = $bindable(),
    branchDivergenceMap,
    isLoadingBranches = false,
    onInspectBranch,
    onSwitchBranch,
    hasRemote,
    hasCommits,
    initialRenameBranch,
    onClose,
    onReloadRepo,
    onStatus,
    onRequestConfirm,
    onPushError,
    onOperationError,
    onCompare,
  }: Props = $props();

  let pushingBranch = $state<string | null>(null);
  let branchSearch = $state("");
  let newBranchName = $state("");
  let branchToRename = $state<string | null>(null);
  let renameBranchInput = $state("");
  let alsoRenameOnRemote = $state(false);
  let branchToDelete = $state<BranchInfo | null>(null);
  let alsoDeleteOnRemote = $state(false);
  let hoveredBranchName = $state<string | null>(null);
  let focusedBranchName = $state<string | null>(null);
  let inlineError = $state("");
  let branchFilterTab = $state<"all" | "local" | "remote">("all");
  let isFetchingBranches = $state(false);
  let recentBranches = $state<string[]>([]);
  let pinnedBranches = $state<string[]>([]);
  let previewCache = $state<{ name: string; preview: BranchSwitchPreview } | null>(null);
  let previewPending: string | null = null;
  let previewTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    recentBranches = loadRecentBranches(activeRepo);
    pinnedBranches = loadPinnedBranches(activeRepo);
    previewCache = null;
  });

  const prevBranch = $derived.by(() => {
    void recentBranches;
    return findPreviousBranch(activeRepo, currentBranch);
  });

  const recentChips = $derived(recentBranches.filter((b) => b !== currentBranch && branches.some((x) => x.name === b)).slice(0, 5));
  const showChips = $derived(branchFilterTab === "all" && !branchSearch.trim() && recentChips.length > 0);

  const activePreview = $derived.by(() => {
    const name = focusedBranchName ?? hoveredBranchName;
    return previewCache && previewCache.name === name && name !== currentBranch ? previewCache.preview : undefined;
  });

  $effect(() => {
    void branches;
    previewCache = null;
  });

  onDestroy(() => {
    if (previewTimer) clearTimeout(previewTimer);
  });

  let renameTargetBranch = $derived(branches.find((b) => b.name === branchToRename));

  $effect(() => {
    if (initialRenameBranch && !branchToRename) {
      handleStartRename(initialRenameBranch);
    }
  });

  let localBranches = $derived(branches.filter((b) => !b.is_remote));
  let remoteBranches = $derived(branches.filter((b) => Boolean(b.is_remote)));

  let localBranchNames = $derived(new Set(localBranches.map((b) => b.name)));
  let remoteOnlyBranches = $derived(
    remoteBranches.filter((b) => {
      const slashIdx = b.name.indexOf("/");
      const targetName = slashIdx >= 0 ? b.name.slice(slashIdx + 1) : b.name;
      return !localBranchNames.has(targetName);
    })
  );

  let unifiedBranches = $derived([...localBranches, ...remoteOnlyBranches]);

  let filteredBranches = $derived.by(() => {
    const q = branchSearch.trim().toLowerCase();
    const pool =
      branchFilterTab === "local"
        ? localBranches
        : branchFilterTab === "remote"
          ? remoteBranches
          : unifiedBranches;
    const filtered = q ? pool.filter((b) => b.name.toLowerCase().includes(q)) : pool;
    if (branchFilterTab === "remote" || pinnedBranches.length === 0) return filtered;
    const pinnedSet = new Set(pinnedBranches);
    return [
      ...filtered.filter((b) => pinnedSet.has(b.name)),
      ...filtered.filter((b) => !pinnedSet.has(b.name)),
    ];
  });

  async function handleFetchAllBranches() {
    inlineError = "";
    isFetchingBranches = true;
    try {
      await gitService.fetchAllRemotes(activeRepo);
      branches = await gitService.listBranches(activeRepo);
      onStatus(t("branchModal.fetchedStatus"));
    } catch (err) {
      inlineError = String(err);
      onStatus(String(err), true);
    } finally {
      isFetchingBranches = false;
    }
  }


  async function handleSwitchBranch(name: string, opts?: { bypassDialog?: boolean }) {
    inlineError = "";
    const ok = await onSwitchBranch(name, opts);
    if (ok) onClose();
  }

  function scheduleBranchPreview(name: string) {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => {
      void loadBranchPreview(name);
    }, 150);
  }

  async function loadBranchPreview(name: string) {
    if (previewCache?.name === name || previewPending === name) return;
    previewPending = name;
    try {
      const preview = await gitService.previewBranchSwitch(activeRepo, name);
      previewCache = { name, preview };
    } catch {
      // Preview is best-effort; ignore failures (e.g. branch removed mid-hover).
    } finally {
      if (previewPending === name) previewPending = null;
    }
  }

  function handleBranchListKeyDown(e: KeyboardEvent & { currentTarget: HTMLDivElement }) {
    const rows = Array.from(
      e.currentTarget.querySelectorAll<HTMLButtonElement>("[data-branch-row]")
    );
    if (rows.length === 0) return;
    const cols = Math.max(
      1,
      getComputedStyle(e.currentTarget).gridTemplateColumns.split(" ").filter(Boolean).length
    );
    const activeIdx = rows.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "ArrowDown") {
      e.preventDefault();
      (rows[Math.min(activeIdx + cols, rows.length - 1)] ?? rows[0]).focus({ preventScroll: false });
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      (rows[Math.max(activeIdx - cols, 0)] ?? rows[rows.length - 1]).focus({ preventScroll: false });
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      (rows[Math.min(activeIdx + 1, rows.length - 1)] ?? rows[0]).focus({ preventScroll: false });
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      (rows[Math.max(activeIdx - 1, 0)] ?? rows[rows.length - 1]).focus({ preventScroll: false });
    } else if (e.key === "Home") {
      e.preventDefault();
      rows[0].focus({ preventScroll: false });
    } else if (e.key === "End") {
      e.preventDefault();
      rows[rows.length - 1].focus({ preventScroll: false });
    }
  }

  async function handleOpenBranchWorktree(b: BranchInfo) {
    const path = `${activeRepo}-wt-${b.name.replace(/\//g, "-")}`;
    try {
      await gitService.addWorktree(activeRepo, path, b.name, false);
      await gitService.openInFileManager(path);
      onStatus(t("branchSwitch.worktreeOpened", { path }));
    } catch (err) {
      inlineError = String(err);
      onStatus(String(err), true);
    }
  }

  async function handleCreateBranch() {
    const name = newBranchName.trim();
    if (!name) {
      inlineError = t("branchModal.emptyNameError");
      return;
    }
    inlineError = "";
    try {
      await gitService.createBranch(activeRepo, name);
      onStatus(t("branchModal.createdStatus", { name }));
      await onReloadRepo();
      onClose();
    } catch (err) {
      inlineError = String(err);
      onStatus(String(err), true);
    }
  }

  function promptDeleteBranch(b: BranchInfo) {
    if (b.is_current) {
      inlineError = t("branchModal.cannotDeleteCurrentTooltip");
      return;
    }
    inlineError = "";
    branchToRename = null;
    branchToDelete = b;
    alsoDeleteOnRemote = false;
  }

  async function handleExecuteDelete() {
    if (!branchToDelete) return;
    const target = branchToDelete;
    const deletedName = target.name;
    branchToDelete = null;
    inlineError = "";

    // Optimistic UI update: instantly remove from list (0ms latency)
    branches = branches.filter((b) => b.name !== deletedName);

    try {
      if (target.is_remote) {
        onStatus(t("branchModal.deletingRemoteStatus", { name: target.name }));
        await gitService.deleteRemoteBranch(activeRepo, target.name, target.remote_name || undefined);
        branches = await gitService.listBranches(activeRepo);
        await onReloadRepo();
        onStatus(t("branchModal.deletedRemoteStatus", { name: target.name }));
      } else {
        await gitService.deleteBranch(activeRepo, target.name, true);
        if (alsoDeleteOnRemote && hasRemote && (target.upstream || target.is_pushed)) {
          const rem = target.upstream?.split("/")[0] || "origin";
          if (!target.upstream_gone) {
            try {
              onStatus(t("branchModal.deletingRemoteStatus", { name: target.name }));
              await gitService.deleteRemoteBranch(activeRepo, target.name, rem);
            } catch (rErr) {
              onStatus(String(rErr), true);
            }
          }
        }
        branches = await gitService.listBranches(activeRepo);
        await onReloadRepo();
        onStatus(t("branchModal.deletedStatus", { name: target.name }));
      }
    } catch (err) {
      // Rollback on unexpected error
      branches = await gitService.listBranches(activeRepo);
      inlineError = String(err);
      onStatus(String(err), true);
    }
  }

  function handleStartRename(name: string) {
    branchToRename = name;
    renameBranchInput = name;
    alsoRenameOnRemote = false;
    branchToDelete = null;
    inlineError = "";
  }

  async function handleConfirmRename() {
    if (!branchToRename) return;
    const oldName = branchToRename;
    const newName = renameBranchInput.trim();
    if (!newName || newName === oldName) {
      branchToRename = null;
      return;
    }
    const targetBranch = branches.find((b) => b.name === oldName);
    const syncRemote = alsoRenameOnRemote && hasRemote && targetBranch && (targetBranch.upstream || targetBranch.is_pushed);
    const remoteTarget = targetBranch?.upstream?.split("/")[0] || "origin";
    const wasUpstreamGone = targetBranch?.upstream_gone ?? false;

    // Optimistic UI update: instantly rename in branches list (0ms latency)
    branches = branches.map((b) => (b.name === oldName ? { ...b, name: newName } : b));
    branchToRename = null;
    inlineError = "";

    try {
      await gitService.renameBranch(activeRepo, oldName, newName);
      if (syncRemote) {
        onStatus(t("branchModal.renamingRemoteStatus", { name: newName }));
        if (!wasUpstreamGone) {
          try {
            await gitService.deleteRemoteBranch(activeRepo, oldName, remoteTarget);
          } catch (remoteErr) {
            onStatus(String(remoteErr), true);
          }
        }
        await gitService.gitPush(activeRepo, remoteTarget, newName);
      }
      branches = await gitService.listBranches(activeRepo);
      await onReloadRepo();
      onStatus(t("branchModal.renamedStatus", { name: newName }));
    } catch (err) {
      // Rollback on unexpected error
      branches = await gitService.listBranches(activeRepo);
      inlineError = String(err);
      onStatus(String(err), true);
    }
  }

  function handleMergeBranch(targetName: string) {
    onRequestConfirm(
      t("branchModal.mergeConfirmTitle"),
      t("branchModal.mergeConfirmMsg", { target: targetName, current: formatBranchDisplay(currentBranch) }),
      async () => {
        try {
          onStatus(t("branchModal.mergingStatus", { name: targetName }));
          const res = await gitService.mergeBranch(activeRepo, targetName);
          onStatus(res || t("branchModal.mergedStatus"));
          await onReloadRepo();
          onClose();
        } catch (err) {
          const errStr = String(err);
          let handled = false;
          if (onOperationError) {
            handled = Boolean(
              await onOperationError(errStr, "Merge", async () => {
                const r = await gitService.mergeBranch(activeRepo, targetName);
                onStatus(r || t("branchModal.mergedStatus"));
                await onReloadRepo();
              })
            );
          }
          if (handled) {
            onClose();
          } else {
            inlineError = errStr;
            onStatus(errStr, true);
          }
        }
      },
      false
    );
  }

  function handleRebase(targetName: string) {
    onRequestConfirm(
      t("branchModal.rebaseConfirmTitle"),
      t("branchModal.rebaseConfirmMsg", { current: formatBranchDisplay(currentBranch), target: targetName }),
      async () => {
        try {
          onStatus(t("branchModal.rebasingStatus", { name: targetName }));
          const res = await gitService.rebaseBranch(activeRepo, targetName);
          onStatus(res || t("branchModal.rebasedStatus"));
          await onReloadRepo();
          onClose();
        } catch (err) {
          const errStr = String(err);
          let handled = false;
          if (onOperationError) {
            handled = Boolean(
              await onOperationError(errStr, "Rebase", async () => {
                const r = await gitService.rebaseBranch(activeRepo, targetName);
                onStatus(r || t("branchModal.rebasedStatus"));
                await onReloadRepo();
              })
            );
          }
          if (handled) {
            onClose();
          } else {
            inlineError = errStr;
            onStatus(errStr, true);
          }
        }
      },
      false
    );
  }

  async function handlePushBranch(name: string) {
    inlineError = "";
    pushingBranch = name;
    try {
      onStatus(t("branchModal.pushingStatus", { name }));
      const res = await gitService.gitPush(activeRepo, undefined, name);
      branches = await gitService.listBranches(activeRepo);
      await onReloadRepo();
      onStatus(res || t("branchModal.pushedStatus", { name }));
    } catch (err) {
      inlineError = String(err);
      let handled = false;
      if (onPushError) {
        handled = Boolean(await onPushError(inlineError, name));
      }
      if (!handled) {
        onStatus(t("branchModal.pushFailedStatus", { name, err: String(err) }), true);
      }
    } finally {
      pushingBranch = null;
    }
  }

  function openBranchContextMenu(e: MouseEvent, b: BranchInfo) {
    const items: ContextMenuItem[] = [];

    if (b.is_remote) {
      items.push({
        label: t("ctx.branch.switchTo"),
        onSelect: () => {
          void handleSwitchBranch(b.name);
        },
      });
      items.push({
        label: t("ctx.branch.openWorktree"),
        onSelect: () => {
          void handleOpenBranchWorktree(b);
        },
      });
      items.push({
        label: t("ctx.branch.mergeInto", { target: formatBranchDisplay(currentBranch) }),
        onSelect: () => handleMergeBranch(b.name),
      });
      items.push({
        label: t("ctx.branch.rebaseOnto", {
          current: formatBranchDisplay(currentBranch),
          target: b.name,
        }),
        onSelect: () => handleRebase(b.name),
      });
      items.push({
        label: t("ctx.branch.copyName"),
        onSelect: () => {
          void copyTextToClipboard(
            b.name,
            onStatus,
            t("ctx.status.copiedBranch", { branch: b.name })
          );
        },
      });
      items.push({ type: "divider" });
      items.push({
        label: t("ctx.branch.deleteRemote"),
        danger: true,
        onSelect: () => promptDeleteBranch(b),
      });
      openContextMenu(e, items);
      return;
    }

    if (!b.is_current) {
      items.push({
        label: t("ctx.branch.switchTo"),
        onSelect: () => {
          void handleSwitchBranch(b.name);
        },
      });
      items.push({
        label: t("ctx.branch.openWorktree"),
        onSelect: () => {
          void handleOpenBranchWorktree(b);
        },
      });
    }
    if (hasRemote && hasCommits && (!b.is_pushed || b.ahead > 0)) {
      items.push({
        label: t("ctx.branch.push"),
        disabled: pushingBranch === b.name,
        onSelect: () => {
          void handlePushBranch(b.name);
        },
      });
    }
    if (!b.is_current) {
      items.push({
        label: t("ctx.branch.mergeInto", { target: formatBranchDisplay(currentBranch) }),
        onSelect: () => handleMergeBranch(b.name),
      });
      items.push({
        label: t("ctx.branch.rebaseOnto", {
          current: formatBranchDisplay(currentBranch),
          target: b.name,
        }),
        onSelect: () => handleRebase(b.name),
      });
      if (onCompare) {
        items.push({
          label: t("ctx.branch.compareWithActive", { branch: formatBranchDisplay(currentBranch) }),
          onSelect: () => {
            onCompare(currentBranch, b.name);
            onClose();
          },
        });
      }
    }

    items.push({ type: "divider" });
    items.push({
      label: b.is_current ? t("ctx.branch.renameActive") : t("ctx.branch.rename"),
      onSelect: () => handleStartRename(b.name),
    });
    items.push({
      label: t("ctx.branch.copyName"),
      onSelect: () => {
        void copyTextToClipboard(
          b.name,
          onStatus,
          t("ctx.status.copiedBranch", { branch: b.name })
        );
      },
    });
    items.push({
      label: t("ctx.branch.delete"),
      danger: !b.is_current,
      disabled: b.is_current,
      onSelect: () => {
        if (!b.is_current) promptDeleteBranch(b);
      },
    });

    openContextMenu(e, items);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="modal-overlay"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
>
  <div
    class="modal-dialog branch-modal-dialog"
    style="--modal-w: 720px;"
    role="dialog"
    aria-modal="true"
    aria-labelledby="branch-modal-title"
  >
    <div class="modal-header">
      <span id="branch-modal-title">{t("branchModal.title")}</span>
      <button type="button" class="icon-btn" onclick={onClose} aria-label={t("common.closeDialog")}>
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
          <path d="M3.72 3.72a.75.75 0 0 1 1.06 0L8 6.94l3.22-3.22a.749.749 0 0 1 1.275.326.749.749 0 0 1-.215.734L9.06 8l3.22 3.22a.749.749 0 0 1-.326 1.275.749.749 0 0 1-.734-.215L8 9.06l-3.22 3.22a.751.751 0 0 1-1.042-.018.751.751 0 0 1-.018-1.042L6.94 8 3.72 4.78a.75.75 0 0 1 0-1.06Z" />
        </svg>
      </button>
    </div>

    <div class="modal-body">


      <input
        type="search"
        class="form-input"
        aria-label={t("branchModal.filterAria")}
        placeholder={t("branchModal.filterPlaceholder")}
        bind:value={branchSearch}
      />
      {#if prevBranch || showChips}
        <div class="branch-quick-row">
          {#if prevBranch}
            <button type="button" class="btn-secondary btn-xs" onclick={() => handleSwitchBranch(prevBranch)}>
              {t("branchModal.previousBranch", { name: prevBranch })}
            </button>
          {/if}
          {#if showChips}
            <span class="branch-quick-label">{t("branchModal.recentLabel")}:</span>
            {#each recentChips as rb (rb)}
              <button type="button" class="btn btn-secondary branch-chip" onclick={() => handleSwitchBranch(rb)}>{rb}</button>
            {/each}
          {/if}
        </div>
      {/if}
      {#if hasRemote}
        <div class="branch-toolbar">
          <div class="branch-tabs" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={branchFilterTab === "all"}
              class="branch-tab {branchFilterTab === 'all' ? 'active' : ''}"
              onclick={() => (branchFilterTab = "all")}
            >
              {t("branchModal.tabAll", { count: unifiedBranches.length })}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={branchFilterTab === "local"}
              class="branch-tab {branchFilterTab === 'local' ? 'active' : ''}"
              onclick={() => (branchFilterTab = "local")}
            >
              {t("branchModal.tabLocal", { count: localBranches.length })}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={branchFilterTab === "remote"}
              class="branch-tab {branchFilterTab === 'remote' ? 'active' : ''}"
              onclick={() => (branchFilterTab = "remote")}
            >
              {t("branchModal.tabRemote", { count: remoteBranches.length })}
            </button>
          </div>
          <button
            type="button"
            class="btn-secondary btn-xs"
            disabled={isFetchingBranches}
            onclick={handleFetchAllBranches}
          >
            {isFetchingBranches ? t("branchModal.fetchingBtn") : t("branchModal.fetchAllBtn")}
          </button>
        </div>
      {/if}
      <div style="display: flex; flex-wrap: wrap; gap: 6px;">
        <input
          type="text"
          class="form-input"
          aria-label={t("branchModal.newNameAria")}
          placeholder={t("branchModal.newNamePlaceholder")}
          style="flex: 1 1 180px;"
          bind:value={newBranchName}
          onkeydown={(e) => {
            if (e.key === "Enter") handleCreateBranch();
          }}
        />
        <button type="button" onclick={handleCreateBranch} class="btn-primary">{t("branchModal.createBtn")}</button>
      </div>

      {#if inlineError}
        <div class="alert-banner" style="border-radius: var(--radius-sm); border: 1px solid var(--danger-border);">
          <span>{inlineError}</span>
        </div>
      {/if}

      {#if branchToDelete}
        <div style="display: flex; flex-direction: column; gap: 8px; padding: 10px; background: var(--bg-subtle); border-radius: var(--radius-sm); border: 1px solid var(--danger-border);">
          <div style="font-size: 12px; font-weight: 600; color: var(--danger-text);">
            {branchToDelete.is_remote ? t("branchModal.deleteRemoteTitle") : t("branchModal.deleteTitle")}
          </div>
          <div style="font-size: 11px; color: var(--text-secondary); line-height: 1.4;">
            {branchToDelete.is_remote
              ? t("branchModal.deleteRemoteMsg", { name: branchToDelete.name })
              : t("branchModal.deleteMsg", { name: branchToDelete.name })}
          </div>
          {#if !branchToDelete.is_remote && hasRemote && (branchToDelete.upstream || branchToDelete.is_pushed)}
            <label style="display: inline-flex; align-items: center; gap: 6px; font-size: 11px; cursor: pointer; color: var(--text-primary);">
              <input type="checkbox" bind:checked={alsoDeleteOnRemote} />
              <span>{t("branchModal.alsoDeleteRemoteCheckbox", { upstream: branchToDelete.upstream || branchToDelete.name })}</span>
            </label>
          {/if}
          <div style="display: flex; gap: 6px; justify-content: flex-end; margin-top: 2px;">
            <button type="button" onclick={() => (branchToDelete = null)} class="btn-secondary btn-xs">{t("common.cancel")}</button>
            <button type="button" onclick={handleExecuteDelete} class="btn-primary btn-xs btn-danger">{t("common.delete")}</button>
          </div>
        </div>
      {/if}

      {#if branchToRename}
        <div style="display: flex; flex-direction: column; gap: 8px; padding: 10px; background: var(--bg-subtle); border-radius: var(--radius-sm); border: 1px solid var(--border-default);">
          <div style="font-size: 12px; font-weight: 600; color: var(--text-primary);">
            {t("branchModal.renameLabel", { name: branchToRename })}
          </div>
          <div style="display: flex; gap: 6px; align-items: center;">
            <input
              type="text"
              class="form-input"
              aria-label={t("branchModal.renameAria")}
              bind:value={renameBranchInput}
              style="flex: 1; font-size: 11px;"
              onkeydown={(e) => {
                if (e.key === "Enter") handleConfirmRename();
              }}
            />
          </div>
          {#if renameTargetBranch && hasRemote && (renameTargetBranch.upstream || renameTargetBranch.is_pushed)}
            <label style="display: inline-flex; align-items: center; gap: 6px; font-size: 11px; cursor: pointer; color: var(--text-secondary);">
              <input type="checkbox" bind:checked={alsoRenameOnRemote} />
              <span>{t("branchModal.alsoRenameRemoteCheckbox", { upstream: renameTargetBranch.upstream || renameTargetBranch.name })}</span>
            </label>
          {/if}
          <div style="display: flex; gap: 6px; justify-content: flex-end; margin-top: 2px;">
            <button type="button" onclick={() => (branchToRename = null)} class="btn-secondary btn-xs">{t("common.cancel")}</button>
            <button type="button" onclick={handleConfirmRename} class="btn-primary btn-xs">{t("common.save")}</button>
          </div>
        </div>
      {/if}

      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="list-box" onkeydown={handleBranchListKeyDown}>
        {#if filteredBranches.length === 0}
          <div style="padding: 20px; text-align: center; color: var(--text-muted); font-size: 12px;">
            {#if isLoadingBranches}
              {t("branchModal.loading")}
            {:else if !hasCommits && branches.length === 0}
              {t("branchModal.unbornEmpty", { branch: formatBranchDisplay(currentBranch) })}
            {:else}
              {t("branchModal.noneFound")}
            {/if}
          </div>
        {:else}
          {#each filteredBranches as b (b.name)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="list-row {b.is_current ? 'is-active' : ''}"
              oncontextmenu={(e) => openBranchContextMenu(e, b)}
              onmouseenter={() => {
                hoveredBranchName = b.name;
                if (!b.is_current) {
                  onInspectBranch?.(b.name);
                  scheduleBranchPreview(b.name);
                }
              }}
              onmouseleave={() => {
                if (hoveredBranchName === b.name) {
                  hoveredBranchName = null;
                }
              }}
            >
              <button
                type="button"
                data-branch-row
                data-branch-name={b.name}
                onclick={() => handleSwitchBranch(b.name)}
                onkeydown={(e) => {
                  if (e.key === "Enter" && e.ctrlKey) {
                    e.preventDefault();
                    void handleSwitchBranch(b.name, { bypassDialog: true });
                  }
                }}
                title={b.is_remote ? t("branchModal.checkoutRemoteTitle", { name: b.name }) : t("branchModal.directSwitchTitle")}
                onfocus={() => {
                  focusedBranchName = b.name;
                  if (!b.is_current) {
                    onInspectBranch?.(b.name);
                    scheduleBranchPreview(b.name);
                  }
                }}
                onblur={() => {
                  if (focusedBranchName === b.name) {
                    focusedBranchName = null;
                  }
                }}
                style="flex: 1; min-width: 0; max-width: 100%; text-align: left; display: flex; align-items: center; gap: 6px;"
              >
                <span style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; {b.is_current ? 'font-weight: 600;' : ''}">
                  {b.name}
                </span>
                {#if b.is_remote}
                  <span class="badge-accent" style="flex-shrink: 0;">{b.remote_name || t("branchModal.remoteBadge")}</span>
                {:else if b.is_current}
                  <span style="color: var(--text-accent); font-size: 10px; font-weight: 600; flex-shrink: 0;">{t("branchModal.activeTag")}</span>
                {/if}
                {#if !b.is_remote}
                  {#if b.upstream_gone}
                    <span class="badge-warn" style="flex-shrink: 0;" title={t("branchModal.remoteGoneTitle", { upstream: b.upstream || "" })}>
                      {t("branchModal.remoteGone")}
                    </span>
                  {:else if !hasRemote}
                    <span class="badge-neutral" style="flex-shrink: 0;" title={t("branchModal.localOnlyTitle")}>
                      {t("branchModal.localOnly")}
                    </span>
                  {:else if b.upstream}
                    {#if b.ahead === 0 && b.behind === 0}
                      <span class="badge-success" style="flex-shrink: 0;" title={t("branchModal.syncedTitle", { upstream: b.upstream })}>
                        {t("branchModal.synced")}
                      </span>
                    {:else}
                      <span class="badge-warning tabular-nums" style="flex-shrink: 0;" title={t("branchModal.upstreamTitle", { upstream: b.upstream })}>
                        {b.ahead > 0 ? `${t("branchModal.unpushedPrefix")} ↑${b.ahead}` : ""}{b.ahead > 0 && b.behind > 0 ? " " : ""}{b.behind > 0 ? `↓${b.behind}` : ""}
                      </span>
                    {/if}
                  {:else if b.is_pushed}
                    <span class="badge-neutral" style="flex-shrink: 0;" title={t("branchModal.onRemoteTitle")}>
                      {t("branchModal.onRemote")}
                    </span>
                  {:else}
                    <span class="badge-warning" style="flex-shrink: 0;" title={t("branchModal.neverPushedTitle")}>
                      {t("branchModal.unpushedPrefix")}
                    </span>
                  {/if}
                {/if}
                {#if !b.is_current && (hoveredBranchName === b.name || focusedBranchName === b.name) && branchDivergenceMap[b.name]}
                  {@const div = branchDivergenceMap[b.name]}
                  {#if div.ahead > 0 || div.behind > 0}
                    <span class="tabular-nums" style="font-size: 10px; color: var(--text-muted); font-family: var(--font-mono); display: inline-flex; gap: 4px; flex-shrink: 0;" title={t("branchModal.divergenceTitle", { branch: formatBranchDisplay(currentBranch) })}>
                      {#if div.ahead > 0}<span style="color: var(--diff-add-text);">+{div.ahead}</span>{/if}
                      {#if div.behind > 0}<span style="color: var(--diff-del-text);">-{div.behind}</span>{/if}
                    </span>
                  {/if}
                {/if}
              </button>

              <div class="branch-row-actions">
                {#if !b.is_remote}
                  <button
                    type="button"
                    class="btn-secondary btn-xs"
                    title={pinnedBranches.includes(b.name) ? t("branchModal.unpinTitle") : t("branchModal.pinTitle")}
                    aria-label={pinnedBranches.includes(b.name) ? t("branchModal.unpinTitle") : t("branchModal.pinTitle")}
                    aria-pressed={pinnedBranches.includes(b.name)}
                    onclick={(e) => {
                      e.stopPropagation();
                      pinnedBranches = togglePinnedBranch(activeRepo, b.name);
                    }}
                  >
                    {pinnedBranches.includes(b.name) ? "★" : "☆"}
                  </button>
                {/if}
                {#if !b.is_remote && hasRemote && hasCommits && (!b.is_pushed || b.ahead > 0)}
                  <button
                    type="button"
                    onclick={() => handlePushBranch(b.name)}
                    disabled={pushingBranch === b.name}
                    class="btn-primary btn-xs"
                    title={b.upstream
                      ? t("branchModal.pushToTitle", { upstream: b.upstream })
                      : t("branchModal.pushSetUpstreamTitle", { name: b.name })}
                  >
                    {pushingBranch === b.name ? t("branchModal.pushingBtn") : t("branchModal.pushBtn")}
                  </button>
                {/if}
                {#if !b.is_current}
                  {#if onCompare}
                    <button
                      type="button"
                      onclick={() => {
                        onCompare(currentBranch, b.name);
                        onClose();
                      }}
                      class="btn-secondary btn-xs"
                      title={t("branchModal.compareBtnTitle", { name: b.name })}
                    >
                      {t("branchModal.compareBtn")}
                    </button>
                  {/if}
                  <button type="button" onclick={() => handleMergeBranch(b.name)} class="btn-secondary btn-xs" title={t("branchModal.mergeTitle")}>
                    {t("branchModal.mergeBtn")}
                  </button>
                  <button type="button" onclick={() => handleRebase(b.name)} class="btn-secondary btn-xs" title={t("branchModal.rebaseTitle")}>
                    {t("branchModal.rebaseBtn")}
                  </button>
                {/if}
                {#if !b.is_remote}
                  <button
                    type="button"
                    onclick={() => handleStartRename(b.name)}
                    class="btn-secondary btn-xs"
                    title={t("branchModal.renameTitle")}
                  >
                    {t("branchModal.renameBtn")}
                  </button>
                  <button
                    type="button"
                    onclick={() => {
                      if (!b.is_current) promptDeleteBranch(b);
                    }}
                    disabled={b.is_current}
                    class="btn-secondary btn-xs btn-danger branch-delete-btn"
                    style={b.is_current ? "opacity: 0.45; cursor: not-allowed;" : ""}
                    title={b.is_current ? t("branchModal.cannotDeleteCurrentTooltip") : t("branchModal.deleteBtnTitle")}
                  >
                    {t("branchModal.deleteBtn")}
                  </button>
                {:else}
                  <button
                    type="button"
                    onclick={() => promptDeleteBranch(b)}
                    class="btn-secondary btn-xs btn-danger branch-delete-btn"
                    title={t("branchModal.deleteRemoteBtnTitle")}
                  >
                    {t("branchModal.deleteRemoteBtn")}
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        {/if}
      </div>
      <div class="branch-preview-pane" aria-live="polite">
        {#if activePreview}
          <div>{t("branchModal.previewCommits", { count: activePreview.local_commits.length, branch: activePreview.target_branch })}</div>
          <div>{t("branchModal.previewChangedFiles", { count: activePreview.changed_count ?? activePreview.changed_files.length })}</div>
          {#if activePreview.changed_files.length > 0}
            <div class="branch-preview-files">
              {#each activePreview.changed_files.slice(0, 5) as f (f)}
                <code>{f}</code>
              {/each}
            </div>
          {/if}
          {#if activePreview.overlapping_files.length > 0}
            <div class="branch-preview-overlap">{t("branchModal.previewOverlapWarning", { files: activePreview.overlapping_files.slice(0, 3).join(", ") + (activePreview.overlapping_files.length > 3 ? ` +${activePreview.overlapping_files.length - 3}` : "") })}</div>
          {/if}
        {:else}
          <div>{t("branchModal.previewHint")}</div>
        {/if}
      </div>
    </div>

    <div class="modal-actions">
      <button type="button" class="btn-secondary" onclick={onClose}>{t("common.close")}</button>
    </div>
  </div>
</div>

<style>
  .branch-preview-pane {
    margin-top: 8px;
    padding: 8px 10px;
    border: 1px solid var(--border-default);
    border-radius: var(--radius-md, 6px);
    background: var(--bg-canvas);
    min-height: 88px;
    box-sizing: border-box;
    font-size: 12px;
    color: var(--text-muted);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .branch-preview-files {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    font-family: var(--font-mono);
    font-size: 11px;
  }
  .branch-preview-overlap {
    color: var(--diff-del-text);
  }
  .branch-quick-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 8px;
    font-size: 11px;
  }
  .branch-quick-label {
    color: var(--text-muted);
  }
  .branch-chip {
    padding: 2px 8px;
    font-size: 11px;
  }
  .branch-modal-dialog :global(.modal-body) {
    overflow: hidden;
  }

  :global(.branch-modal-dialog .modal-body > *) {
    flex-shrink: 0;
  }

  .branch-modal-dialog :global(.list-box) {
    flex: 1 1 auto;
    flex-shrink: 1;
    min-height: 96px;
    max-height: none;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    padding: 8px;
    align-content: start;
  }
  .branch-modal-dialog :global(.list-box > div:only-child) {
    grid-column: 1 / -1;
  }
  .branch-modal-dialog :global(.list-row) {
    flex-wrap: wrap;
    row-gap: 6px;
    flex-direction: column;
    align-items: stretch;
    border: 1px solid var(--border-default);
    border-radius: var(--radius-sm);
    background-color: var(--bg-panel);
    min-width: 0;
  }
  .branch-modal-dialog :global(.list-row.is-active) {
    background-color: var(--bg-selected);
  }

  .branch-modal-dialog :global(.branch-row-actions) {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-start;
    gap: 4px;
  }

  @media (max-width: 480px) {
    .branch-modal-dialog :global(.list-box) {
      grid-template-columns: 1fr;
    }
  }


  @media (max-height: 480px) {
    .branch-modal-dialog :global(.modal-body) {
      overflow-y: auto;
    }

    .branch-modal-dialog :global(.list-box) {
      flex: 0 1 auto;
    }
  }
</style>
