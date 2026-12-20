<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import Icon from "../components/Icon.svelte";
  import { categoryColor } from "../lib/categories";
  import {
    errorMessage,
    isMock,
    pickFolder,
    preview as fetchPreview,
    sort as sortRequest,
    type AppInfo,
    type Preview,
    type SortOutcome,
  } from "../lib/api";
  import { baseName, plural, relativePath } from "../lib/format";
  import { session } from "../lib/session.svelte";

  let { info, onOpenHistory }: { info: AppInfo | null; onOpenHistory: () => void } = $props();

  let source = $state("");
  let dest = $state("");
  let date = $state("modified");
  let duplicates = $state("rename");

  let plan = $state<Preview | null>(null);
  let outcome = $state<SortOutcome | null>(null);
  let error = $state<string | null>(null);
  let busy = $state<"preview" | "sort" | null>(null);
  let confirming = $state(false);
  let dragging = $state(false);
  let confirmTimer: number | undefined;

  let defaultsApplied = false;
  $effect(() => {
    if (info && !defaultsApplied) {
      date = info.date;
      duplicates = info.duplicates;
      defaultsApplied = true;
    }
  });

  const request = $derived({
    path: source.trim(),
    dest: dest.trim() || null,
    date,
    duplicates,
  });
  const canSort = $derived(plan !== null && plan.total > 0 && busy === null);
  const countEntries = $derived(plan ? Object.entries(plan.counts) : []);

  function invalidate() {
    plan = null;
    outcome = null;
    error = null;
    confirming = false;
  }

  function onPathInput() {
    if (plan || outcome || error || confirming) {
      invalidate();
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      void runPreview();
    }
  }

  async function browse(target: "source" | "dest") {
    const destination = target === "dest";
    try {
      const selected = await pickFolder(
        destination ? "Choose a destination folder" : "Choose a folder to sort",
        destination ? dest || source || undefined : source || undefined,
      );
      if (!selected) {
        return;
      }
      if (destination) {
        dest = selected;
        invalidate();
      } else {
        source = selected;
        invalidate();
        await runPreview();
      }
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  async function runPreview() {
    const path = source.trim();
    if (!path) {
      error = "Choose a folder to sort first.";
      return;
    }
    busy = "preview";
    error = null;
    outcome = null;
    confirming = false;
    try {
      plan = await fetchPreview({ ...request });
      session.lastFolder = path;
    } catch (cause) {
      plan = null;
      error = errorMessage(cause);
    } finally {
      busy = null;
    }
  }

  function onSortClick() {
    if (!canSort) {
      return;
    }
    if (!confirming) {
      confirming = true;
      window.clearTimeout(confirmTimer);
      confirmTimer = window.setTimeout(() => {
        confirming = false;
      }, 5000);
      return;
    }
    window.clearTimeout(confirmTimer);
    confirming = false;
    void runSort();
  }

  async function runSort() {
    busy = "sort";
    error = null;
    try {
      const result = await sortRequest({ ...request });
      outcome = result;
      session.lastFolder = request.path;
      try {
        plan = await fetchPreview({ ...request });
      } catch {
        plan = null;
      }
      if (result.failures.length > 0) {
        error = `${plural(result.failures.length, "item")} could not be moved.`;
      }
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busy = null;
    }
  }

  // Accept folders dragged from Explorer/Finder onto the window.
  $effect(() => {
    if (isMock) {
      return;
    }
    let disposed = false;
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (disposed) {
          return;
        }
        if (event.payload.type === "enter" || event.payload.type === "over") {
          dragging = true;
        } else if (event.payload.type === "drop") {
          dragging = false;
          const dropped = event.payload.paths[0];
          if (dropped) {
            source = dropped;
            dest = "";
            invalidate();
            void runPreview();
          }
        } else {
          dragging = false;
        }
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});
    return () => {
      disposed = true;
      dragging = false;
      unlisten?.();
    };
  });
</script>

{#if dragging}
  <div class="drop-overlay">
    <div class="drop-card">
      <div class="drop-icon"><Icon name="folder" size={30} /></div>
      <strong>Drop folder to sort</strong>
      <span>Release to build a preview — nothing moves yet</span>
    </div>
  </div>
{/if}

<div class="screen">
  <header class="screen-header">
    <div>
      <h1>Sort</h1>
      <p>
        Organize a folder into month and file-type folders. Preview first — files only move when
        you sort.
      </p>
    </div>
  </header>

  <section class="card setup" aria-label="Sort options">
    <div class="path-grid">
      <label class="field">
        <span>Folder to sort</span>
        <div class="input-row">
          <input
            class="input"
            type="text"
            spellcheck="false"
            placeholder="C:\Users\you\Downloads"
            bind:value={source}
            oninput={onPathInput}
            onkeydown={onKeydown}
          />
          <button class="btn" type="button" onclick={() => browse("source")}>
            <Icon name="folder" size={15} />Browse…
          </button>
        </div>
      </label>

      <label class="field">
        <span>Destination <em>optional — defaults to the source folder</em></span>
        <div class="input-row">
          <input
            class="input"
            type="text"
            spellcheck="false"
            placeholder="Sort in place"
            bind:value={dest}
            oninput={onPathInput}
            onkeydown={onKeydown}
          />
          <button class="btn" type="button" onclick={() => browse("dest")}>
            <Icon name="folder" size={15} />Browse…
          </button>
        </div>
      </label>
    </div>

    <div class="options-row">
      <label class="field">
        <span>Date source</span>
        <select class="select" bind:value={date} onchange={onPathInput}>
          <option value="modified">Modified date</option>
          <option value="created">Created date</option>
          <option value="exif">EXIF capture date</option>
        </select>
      </label>

      <label class="field">
        <span>Duplicates</span>
        <select class="select" bind:value={duplicates} onchange={onPathInput}>
          <option value="rename">Keep both — rename</option>
          <option value="skip">Skip duplicates</option>
          <option value="dedupe">Remove identical copies</option>
        </select>
      </label>

      <div class="actions">
        <button
          class="btn"
          type="button"
          onclick={runPreview}
          disabled={busy !== null || !source.trim()}
        >
          <Icon name="refresh" size={15} />
          {busy === "preview" ? "Scanning…" : "Preview plan"}
        </button>
        <button
          class={["btn primary", confirming && "confirm"]}
          type="button"
          onclick={onSortClick}
          disabled={!canSort}
        >
          <Icon name={confirming ? "alert" : "sort"} size={15} />
          {#if confirming}
            Confirm — move {plan?.total ?? 0}
          {:else if busy === "sort"}
            Sorting…
          {:else if plan && plan.total > 0}
            Sort {plural(plan.total, "item")}
          {:else}
            Sort
          {/if}
        </button>
      </div>
    </div>
  </section>

  {#if error}
    <div class="banner error" role="alert">
      <Icon name="alert" size={15} />
      <div>
        <strong>Something went wrong</strong>
        <span>{error}</span>
      </div>
    </div>
  {/if}

  {#if outcome}
    <div class="banner ok" role="status">
      <Icon name="check" size={15} />
      <div>
        <strong>Sorted {plural(outcome.moved, "item")} into {outcome.destRoot}</strong>
        {#if outcome.deduplicated > 0}
          <span>
            Removed {plural(outcome.deduplicated, "identical duplicate")}. Restore them from
            History.
          </span>
        {/if}
        {#if outcome.journalError}
          <span>Undo journal not saved: {outcome.journalError}</span>
        {/if}
      </div>
      <button class="btn ghost small" type="button" onclick={onOpenHistory}>View history</button>
    </div>
  {/if}

  {#if outcome && outcome.failures.length > 0}
    <div class="banner error" role="alert">
      <Icon name="alert" size={15} />
      <div>
        <strong>Some items were not moved</strong>
        {#each outcome.failures as failure (failure.path)}
          <span class="failure">{failure.path} — {failure.error}</span>
        {/each}
      </div>
    </div>
  {/if}

  {#if plan}
    <section class="plan" aria-label="Planned moves">
      <div class="stat-grid">
        <div class="card stat">
          <span class="stat-label">Items to move</span>
          <strong class="stat-value">{plan.total}</strong>
        </div>
        <div class={["card stat", plan.deduplicated === 0 && "muted-stat"]}>
          <span class="stat-label">Duplicates to remove</span>
          <strong class="stat-value">{plan.deduplicated}</strong>
        </div>
        <div class={["card stat", plan.skipped === 0 && "muted-stat"]}>
          <span class="stat-label">Duplicates skipped</span>
          <strong class="stat-value">{plan.skipped}</strong>
        </div>
        <div class="card stat dest-stat">
          <span class="stat-label">Destination</span>
          <span class="dest-path mono" title={plan.destRoot}>{plan.destRoot}</span>
        </div>
      </div>

      {#if countEntries.length > 0}
        <div class="chips">
          {#each countEntries as [label, count] (label)}
            <span class="chip">
              <span class="dot" style:background={categoryColor(label)}></span>
              {label}
              <span class="chip-count">{count}</span>
            </span>
          {/each}
        </div>
      {/if}

      {#if plan.total === 0 && plan.deduplicated === 0 && plan.skipped === 0}
        <div class="card empty-state">
          <div class="empty-icon"><Icon name="check" size={22} /></div>
          <h3>Nothing to sort</h3>
          <p>Everything in this folder is already organized or ignored by the current rules.</p>
        </div>
      {/if}

      {#if plan.months.length > 0}
        <div class="card plan-list">
          <div class="plan-list-head">
            <span>Planned moves</span>
            <span title={plan.sourceRoot}>{plan.sourceRoot}</span>
          </div>
          {#each plan.months as month (month.month)}
            <details class="month" open>
              <summary>
                <span class="chev"><Icon name="chevron" size={14} /></span>
                <span class="month-name">{month.month}</span>
                <span class="month-count">{plural(month.files, "item")}</span>
              </summary>
              <div class="month-body">
                {#each month.categories as category (category.category)}
                  <div class="cat">
                    <div class="cat-head">
                      <span class="dot" style:background={categoryColor(category.category)}></span>
                      <strong>{category.category}</strong>
                      <span class="cat-count">{category.files}</span>
                    </div>
                    <ul class="rows">
                      {#each category.items as item (item.to)}
                        <li title={`${item.from}  →  ${item.to}`}>
                          <span class="row-name">{baseName(item.from)}</span>
                          <span class="row-arrow"><Icon name="arrow" size={13} /></span>
                          <span class="row-dest">{relativePath(plan.destRoot, item.to)}</span>
                        </li>
                      {/each}
                    </ul>
                  </div>
                {/each}
              </div>
            </details>
          {/each}
        </div>
      {/if}

      {#if plan.duplicates.length > 0}
        <details class="card dup-list">
          <summary>
            <span class="chev"><Icon name="chevron" size={14} /></span>
            <span class="dup-title">Duplicate candidates</span>
            <span class="month-count">{plan.duplicates.length}</span>
          </summary>
          <ul class="rows dup-rows">
            {#each plan.duplicates as duplicate (duplicate.source)}
              <li title={`Existing: ${duplicate.existing}`}>
                <span class="row-name">{baseName(duplicate.source)}</span>
                <span class="row-arrow"><Icon name="arrow" size={13} /></span>
                <span class="row-dest">{relativePath(plan.destRoot, duplicate.existing)}</span>
              </li>
            {/each}
          </ul>
        </details>
      {/if}
    </section>
  {:else if busy === "preview"}
    <div class="card empty-state">
      <div class="empty-icon"><span class="spin"><Icon name="refresh" size={22} /></span></div>
      <h3>Scanning the folder…</h3>
      <p>Reading file dates and matching them to month and file-type folders.</p>
    </div>
  {:else}
    <div class="card empty-state">
      <div class="empty-icon"><Icon name="folder" size={24} /></div>
      <h3>No plan yet</h3>
      <p>
        Choose a folder above and press <strong>Preview plan</strong>, or drop a folder anywhere on
        this window. Nothing moves until you sort.
      </p>
    </div>
  {/if}
</div>

<style>
  .setup {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
  }

  .path-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .options-row {
    display: flex;
    align-items: flex-end;
    gap: 10px;
  }

  .options-row .field {
    flex: none;
    width: 188px;
  }

  .options-row .actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }

  .failure {
    font-family: var(--font-mono);
    font-size: 11px;
    overflow-wrap: anywhere;
  }

  .plan {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .stat-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(110px, 0.62fr)) minmax(0, 1.7fr);
    gap: 10px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    padding: 10px 12px;
  }

  .stat-label {
    color: var(--text-2);
    font-size: 11px;
    font-weight: 600;
  }

  .stat-value {
    font-size: 22px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.02em;
    line-height: 1.15;
  }

  .muted-stat .stat-value {
    color: var(--text-3);
  }

  .dest-stat {
    justify-content: center;
    gap: 3px;
  }

  .dest-path {
    overflow: hidden;
    color: var(--text);
    font-size: 11.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .plan-list {
    overflow: hidden;
  }

  .plan-list-head {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 9px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text-3);
    font-size: 10.5px;
    font-weight: 650;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .plan-list-head span:last-child {
    max-width: 58%;
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0;
    text-overflow: ellipsis;
    text-transform: none;
    white-space: nowrap;
  }

  .month + .month {
    border-top: 1px solid var(--border);
  }

  .month > summary,
  .dup-list > summary {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    list-style: none;
    cursor: pointer;
    user-select: none;
  }

  .month > summary::-webkit-details-marker,
  .dup-list > summary::-webkit-details-marker {
    display: none;
  }

  .month > summary:hover,
  .dup-list > summary:hover {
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

  .month-name,
  .dup-title {
    font-size: 12.5px;
    font-weight: 650;
  }

  .month-name {
    font-variant-numeric: tabular-nums;
  }

  .month-count {
    margin-left: auto;
    color: var(--text-3);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }

  .month-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 2px 12px 12px 30px;
  }

  .cat-head {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 4px;
    font-size: 12px;
  }

  .cat-head strong {
    font-weight: 650;
  }

  .cat-count {
    color: var(--text-3);
    font-size: 11px;
  }

  .rows {
    display: flex;
    flex-direction: column;
    gap: 1px;
    margin: 0;
    padding: 0;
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

  .dup-list {
    overflow: hidden;
  }

  .dup-rows {
    padding: 0 12px 12px 30px;
  }

  .drop-overlay {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--bg) 72%, transparent);
    backdrop-filter: blur(2px);
  }

  .drop-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 28px 36px;
    border: 2px dashed var(--accent);
    border-radius: 14px;
    background: var(--surface);
    box-shadow: var(--shadow-lg);
  }

  .drop-icon {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    margin-bottom: 6px;
    border-radius: 14px;
    background: var(--accent-soft);
    color: var(--accent-soft-text);
  }

  .drop-card strong {
    font-size: 15px;
  }

  .drop-card span {
    color: var(--text-2);
    font-size: 12px;
  }

  @media (max-width: 860px) {
    .path-grid {
      grid-template-columns: 1fr;
    }

    .options-row {
      flex-wrap: wrap;
    }

    .options-row .actions {
      width: 100%;
      margin-left: 0;
      justify-content: flex-end;
    }

    .stat-grid {
      grid-template-columns: repeat(3, 1fr);
    }

    .dest-stat {
      grid-column: 1 / -1;
    }
  }
</style>
