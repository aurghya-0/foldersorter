<script lang="ts">
  import { untrack } from "svelte";
  import Icon from "../components/Icon.svelte";
  import { categoryColor } from "../lib/categories";
  import { errorMessage, getUsage, pickFolder, type Usage } from "../lib/api";
  import { formatBytes, plural } from "../lib/format";
  import { session } from "../lib/session.svelte";

  let { active }: { active: boolean } = $props();

  let folder = $state(session.lastFolder);
  let usage = $state<Usage | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let loadedFor = $state<string | null>(null);

  const maxBytes = $derived(
    usage && usage.categories.length > 0
      ? Math.max(...usage.categories.map((category) => category.bytes), 1)
      : 1,
  );

  async function analyze(path = folder) {
    const target = path.trim();
    if (!target) {
      error = "Choose a folder to measure first.";
      return;
    }
    busy = true;
    error = null;
    try {
      usage = await getUsage(target);
      loadedFor = target;
      session.lastFolder = target;
    } catch (cause) {
      usage = null;
      loadedFor = null;
      error = errorMessage(cause);
    } finally {
      busy = false;
    }
  }

  async function browse() {
    try {
      const selected = await pickFolder("Choose a folder to analyze", folder || undefined);
      if (!selected) {
        return;
      }
      folder = selected;
      await analyze(selected);
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  // When this tab opens and a folder was used on Sort, analyze it right away.
  let offered = false;
  $effect(() => {
    const last = session.lastFolder;
    if (active && !offered && last) {
      offered = true;
      untrack(() => {
        if (!folder.trim()) {
          folder = last;
        }
        if (!usage && !busy) {
          void analyze(folder);
        }
      });
    }
  });
</script>

<div class="screen">
  <header class="screen-header">
    <div>
      <h1>Usage</h1>
      <p>See how much space files in a folder take, broken down by the type folder they sort into.</p>
    </div>
  </header>

  <section class="card bar" aria-label="Folder to analyze">
    <label class="field grow">
      <span>Folder</span>
      <div class="input-row">
        <input
          class="input"
          type="text"
          spellcheck="false"
          placeholder="C:\Users\you\Downloads"
          bind:value={folder}
          onkeydown={(event) => {
            if (event.key === "Enter") {
              void analyze();
            }
          }}
        />
        <button class="btn" type="button" onclick={browse}>
          <Icon name="folder" size={15} />Browse…
        </button>
        <button class="btn primary" type="button" onclick={() => analyze()} disabled={busy || !folder.trim()}>
          <Icon name={busy ? "refresh" : "usage"} size={15} />
          {busy ? "Scanning…" : "Analyze"}
        </button>
      </div>
    </label>
  </section>

  {#if error}
    <div class="banner error" role="alert">
      <Icon name="alert" size={15} />
      <div>
        <strong>Could not analyze the folder</strong>
        <span>{error}</span>
      </div>
    </div>
  {/if}

  {#if usage}
    <section class="totals">
      <div class="card stat">
        <span class="stat-label">Total size</span>
        <strong class="stat-value">{formatBytes(usage.totalBytes)}</strong>
      </div>
      <div class="card stat">
        <span class="stat-label">Files</span>
        <strong class="stat-value">{usage.totalFiles.toLocaleString()}</strong>
      </div>
      <div class="card stat wide">
        <span class="stat-label">Folder</span>
        <span class="mono path" title={usage.path}>{usage.path}</span>
      </div>
    </section>

    {#if usage.categories.length === 0}
      <div class="card empty-state">
        <div class="empty-icon"><Icon name="check" size={22} /></div>
        <h3>No files to measure</h3>
        <p>This folder is empty or everything in it is ignored by the current rules.</p>
      </div>
    {:else}
      <section class="card breakdown" aria-label="Usage by category">
        <div class="breakdown-head">
          <span>Category</span>
          <span>Size</span>
          <span>Files</span>
        </div>
        <ul>
          {#each usage.categories as category (category.category)}
            <li>
              <div class="cat-line">
                <span class="dot" style:background={categoryColor(category.category)}></span>
                <span class="cat-name">{category.category}</span>
                <span class="cat-size">{formatBytes(category.bytes)}</span>
                <span class="cat-files">{plural(category.files, "file")}</span>
              </div>
              <div class="track" aria-hidden="true">
                <div
                  class="fill"
                  style:width={`${Math.max((category.bytes / maxBytes) * 100, 1.5)}%`}
                  style:background={categoryColor(category.category)}
                ></div>
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {:else if !busy}
    <div class="card empty-state">
      <div class="empty-icon"><Icon name="usage" size={24} /></div>
      <h3>No analysis yet</h3>
      <p>Choose a folder above and press <strong>Analyze</strong> to see its space usage.</p>
    </div>
  {:else}
    <div class="card empty-state">
      <div class="empty-icon"><span class="spin"><Icon name="refresh" size={22} /></span></div>
      <h3>Scanning the folder…</h3>
      <p>Measuring file sizes by type folder.</p>
    </div>
  {/if}
</div>

<style>
  .bar {
    padding: 12px 14px;
  }

  .grow {
    flex: 1;
  }

  .totals {
    display: grid;
    grid-template-columns: minmax(130px, 0.7fr) minmax(110px, 0.6fr) minmax(0, 1.7fr);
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

  .wide {
    justify-content: center;
    gap: 3px;
  }

  .path {
    overflow: hidden;
    font-size: 11.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .breakdown {
    overflow: hidden;
  }

  .breakdown-head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 86px 74px;
    gap: 8px;
    padding: 9px 14px;
    border-bottom: 1px solid var(--border);
    background: var(--surface-2);
    color: var(--text-3);
    font-size: 10.5px;
    font-weight: 650;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .breakdown-head span:not(:first-child) {
    text-align: right;
  }

  ul {
    margin: 0;
    padding: 4px 0;
    list-style: none;
  }

  li {
    padding: 7px 14px;
  }

  li + li {
    border-top: 1px solid color-mix(in srgb, var(--border) 55%, transparent);
  }

  li:hover {
    background: var(--surface-2);
  }

  .cat-line {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
    font-size: 12.5px;
  }

  .cat-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cat-size,
  .cat-files {
    flex: none;
    color: var(--text-2);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .cat-size {
    width: 86px;
  }

  .cat-files {
    width: 74px;
  }

  .track {
    height: 6px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--surface-3);
  }

  .fill {
    height: 100%;
    border-radius: inherit;
    opacity: 0.85;
    transition: width 0.25s ease;
  }

  @media (max-width: 760px) {
    .totals {
      grid-template-columns: 1fr 1fr;
    }

    .wide {
      grid-column: 1 / -1;
    }
  }
</style>
