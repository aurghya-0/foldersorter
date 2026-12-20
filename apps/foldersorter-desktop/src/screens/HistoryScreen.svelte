<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "../components/Icon.svelte";
  import {
    errorMessage,
    getHistory,
    undoRun,
    type RunSummary,
    type UndoOutcome,
  } from "../lib/api";
  import { baseName, formatTimestamp, plural, relativePath } from "../lib/format";

  let { active }: { active: boolean } = $props();

  let runs = $state<RunSummary[]>([]);
  let loading = $state(false);
  let undoBusy = $state(false);
  let confirmingUndo = $state(false);
  let error = $state<string | null>(null);
  let notice = $state<UndoOutcome | null>(null);
  let confirmTimer: number | undefined;

  const undoable = $derived(runs.find((run) => !run.undone) ?? null);

  async function refresh() {
    loading = true;
    error = null;
    try {
      runs = await getHistory();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void refresh();
  });

  // The journal can change while the user is on Sort; reload when the tab opens.
  $effect(() => {
    if (active) {
      void refresh();
    }
  });

  function onUndoClick() {
    if (!undoable || undoBusy) {
      return;
    }
    if (!confirmingUndo) {
      confirmingUndo = true;
      window.clearTimeout(confirmTimer);
      confirmTimer = window.setTimeout(() => {
        confirmingUndo = false;
      }, 5000);
      return;
    }
    window.clearTimeout(confirmTimer);
    confirmingUndo = false;
    void runUndo();
  }

  async function runUndo() {
    undoBusy = true;
    error = null;
    notice = null;
    try {
      const result = await undoRun();
      if (!result) {
        notice = null;
        error = "There is no sort run left to undo.";
      } else {
        notice = result;
      }
      await refresh();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      undoBusy = false;
    }
  }
</script>

<div class="screen">
  <header class="screen-header">
    <div>
      <h1>History</h1>
      <p>Sorts recorded in the shared undo journal. The most recent run can be put back.</p>
    </div>
    <div class="header-actions">
      <button class="btn" type="button" onclick={refresh} disabled={loading || undoBusy}>
        <Icon name="refresh" size={15} />
        {loading ? "Loading…" : "Refresh"}
      </button>
      <button
        class={["btn", confirmingUndo && "confirm"]}
        type="button"
        onclick={onUndoClick}
        disabled={!undoable || loading || undoBusy}
        title={undoable ? `Undo run ${undoable.id}` : "Nothing to undo"}
      >
        <Icon name="undo" size={15} />
        {#if undoBusy}
          Undoing…
        {:else if confirmingUndo}
          Confirm undo
        {:else}
          Undo last sort
        {/if}
      </button>
    </div>
  </header>

  {#if error}
    <div class="banner error" role="alert">
      <Icon name="alert" size={15} />
      <div>
        <strong>Something went wrong</strong>
        <span>{error}</span>
      </div>
    </div>
  {/if}

  {#if notice}
    <div class="banner ok" role="status">
      <Icon name="check" size={15} />
      <div>
        <strong>Restored {plural(notice.restored, "item")} from run {notice.runId}</strong>
        {#if notice.remaining > 0}
          <span>{plural(notice.remaining, "item")} could not be restored.</span>
        {/if}
        {#if notice.failures.length > 0}
          {#each notice.failures as failure (failure.path)}
            <span class="failure">{failure.path} — {failure.error}</span>
          {/each}
        {/if}
      </div>
    </div>
  {/if}

  {#if runs.length === 0 && !loading}
    <div class="card empty-state">
      <div class="empty-icon"><Icon name="history" size={24} /></div>
      <h3>No history yet</h3>
      <p>Sorts you run will appear here, and the latest one can be undone from this screen.</p>
    </div>
  {:else if runs.length > 0}
    <section class="runs" aria-label="Recent runs">
      {#each runs as run (run.id)}
        <details class={["card run", run.undone && "undone"]}>
          <summary>
            <span class="chev"><Icon name="chevron" size={14} /></span>
            <div class="run-main">
              <div class="run-title">
                <strong title={run.destRoot}>{baseName(run.destRoot)}</strong>
                {#if run.undone}
                  <span class="badge">Undone</span>
                {:else if undoable && undoable.id === run.id}
                  <span class="badge ok">Latest</span>
                {/if}
              </div>
              <span class="run-time">{formatTimestamp(run.createdAt)}</span>
            </div>
            <div class="run-meta">
              <span class="run-count">{plural(run.entries, "move")}</span>
              <span class="run-id mono">{run.id}</span>
            </div>
          </summary>
          <div class="run-body">
            <div class="run-paths">
              <div>
                <span class="k">From</span>
                <span class="v mono" title={run.sourceRoot}>{run.sourceRoot}</span>
              </div>
              <div>
                <span class="k">To</span>
                <span class="v mono" title={run.destRoot}>{run.destRoot}</span>
              </div>
            </div>
            {#if run.moves.length > 0}
              <ul class="rows">
                {#each run.moves as move (move.from)}
                  <li title={`${move.from}  →  ${move.to}`}>
                    <span class="row-name">{baseName(move.to)}</span>
                    <span class="row-arrow"><Icon name="arrow" size={13} /></span>
                    <span class="row-dest">
                      {move.dedupe
                        ? `Removed duplicate → ${relativePath(run.destRoot, move.to)}`
                        : relativePath(run.destRoot, move.to)}
                    </span>
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
        </details>
      {/each}
    </section>
  {:else}
    <div class="card empty-state">
      <div class="empty-icon"><span class="spin"><Icon name="refresh" size={22} /></span></div>
      <h3>Loading history…</h3>
    </div>
  {/if}
</div>

<style>
  .header-actions {
    display: flex;
    gap: 8px;
  }

  .banner .failure {
    font-family: var(--font-mono);
    font-size: 11px;
    overflow-wrap: anywhere;
  }

  .runs {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .run {
    overflow: hidden;
  }

  .run > summary {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    list-style: none;
    cursor: pointer;
    user-select: none;
  }

  .run > summary::-webkit-details-marker {
    display: none;
  }

  .run > summary:hover {
    background: var(--surface-2);
  }

  .chev {
    display: inline-flex;
    color: var(--text-3);
    transition: transform 0.12s ease;
  }

  details[open] > summary .chev {
    transform: rotate(90deg);
  }

  .run-main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .run-title {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }

  .run-title strong {
    overflow: hidden;
    font-size: 12.5px;
    font-weight: 650;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .run-time {
    color: var(--text-2);
    font-size: 11.5px;
  }

  .run-meta {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 1px;
  }

  .run-count {
    color: var(--text-2);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .run-id {
    color: var(--text-3);
    font-size: 10.5px;
  }

  .run.undone .run-title strong {
    color: var(--text-2);
  }

  .run-body {
    padding: 2px 12px 12px 8px;
    border-top: 1px solid var(--border);
  }

  .run-paths {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 9px 4px 10px;
  }

  .run-paths > div {
    display: flex;
    gap: 8px;
    min-width: 0;
    font-size: 11.5px;
  }

  .k {
    flex: none;
    width: 32px;
    color: var(--text-3);
    font-weight: 600;
  }

  .v {
    overflow: hidden;
    color: var(--text-2);
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rows {
    display: flex;
    flex-direction: column;
    gap: 1px;
    margin: 0;
    padding: 0 0 0 14px;
    list-style: none;
  }

  .rows li {
    display: grid;
    grid-template-columns: minmax(120px, 0.85fr) 18px minmax(0, 1.4fr);
    align-items: center;
    gap: 5px;
    padding: 3px 4px;
    border-radius: 5px;
    font-size: 12px;
  }

  .rows li:hover {
    background: var(--surface-2);
  }

  .row-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-arrow {
    display: inline-flex;
    color: var(--text-3);
  }

  .row-dest {
    overflow: hidden;
    color: var(--text-2);
    font-family: var(--font-mono);
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
