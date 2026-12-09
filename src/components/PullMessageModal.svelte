<script lang="ts">
  import { t } from "../i18n/index.svelte";

  interface Props {
    open: boolean;
    branchName: string;
    onConfirm: (message: string) => void;
    onCancel: () => void;
  }

  let { open, branchName, onConfirm, onCancel }: Props = $props();

  let message = $state("");
  let textareaEl = $state<HTMLTextAreaElement | null>(null);

  $effect(() => {
    if (open) {
      message = "";
      textareaEl?.focus();
    }
  });

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      onCancel();
    }
  }

  function handleConfirm() {
    onConfirm(message.trim());
  }
</script>

{#if open}
  <div
    class="modal-overlay pull-message-overlay"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) onCancel();
    }}
    onkeydown={handleKeyDown}
  >
    <div
      class="modal-dialog pull-message-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="pull-message-title"
      tabindex="-1"
    >
      <div class="modal-header pull-message-header">
        <div>
          <h2 id="pull-message-title" class="pull-message-title">
            {t("pullMessageModal.title")}
          </h2>
          <p class="pull-message-subtitle">
            {t("pullMessageModal.subtitle", { branch: branchName })}
          </p>
        </div>
      </div>

      <div class="modal-body pull-message-body">
        <textarea
          bind:this={textareaEl}
          bind:value={message}
          class="pull-message-textarea"
          rows="4"
          placeholder={t("pullMessageModal.placeholder")}
          aria-label={t("pullMessageModal.title")}
        ></textarea>
        <p class="pull-message-hint">{t("pullMessageModal.hint")}</p>
      </div>

      <div class="modal-footer pull-message-footer">
        <button type="button" class="btn-secondary btn-sm" onclick={onCancel}>
          {t("pullMessageModal.cancel")}
        </button>
        <button type="button" class="btn-primary btn-sm" onclick={handleConfirm}>
          {t("pullMessageModal.confirm")}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .pull-message-overlay {
    z-index: 110;
  }
  .pull-message-dialog {
    width: min(520px, calc(100vw - 32px));
  }

  .pull-message-header {
    align-items: flex-start;
  }

  .pull-message-title {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .pull-message-subtitle {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .pull-message-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .pull-message-textarea {
    width: 100%;
    box-sizing: border-box;
    padding: 8px 10px;
    background-color: var(--bg-canvas);
    color: var(--text-primary);
    border: 1px solid var(--border-muted);
    border-radius: var(--radius-sm, 4px);
    font: inherit;
    font-size: 13px;
    line-height: 1.45;
    resize: vertical;
  }

  .pull-message-textarea:focus {
    outline: 2px solid var(--accent-solid, #6366f1);
    outline-offset: 1px;
  }

  .pull-message-hint {
    margin: 0;
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .pull-message-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
