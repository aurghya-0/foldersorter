<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import { errorMessage, saveDefaults, type AppInfo } from "../lib/api";

  let { info, onInfo }: { info: AppInfo | null; onInfo: (info: AppInfo) => void } = $props();

  let date = $state("modified");
  let duplicates = $state("rename");
  let saving = $state(false);
  let error = $state<string | null>(null);
  let saved = $state(false);

  let synced = false;
  $effect(() => {
    if (info && !synced) {
      date = info.date;
      duplicates = info.duplicates;
      synced = true;
    }
  });

  const dirty = $derived(info !== null && (date !== info.date || duplicates !== info.duplicates));

  async function save() {
    saving = true;
    error = null;
    saved = false;
    try {
      const next = await saveDefaults(date, duplicates);
      onInfo(next);
      saved = true;
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  const extensionRows = $derived(
    info ? Object.entries(info.extensions).sort(([a], [b]) => a.localeCompare(b)) : [],
  );
</script>

<div class="screen">
  <header class="screen-header">
    <div>
      <h1>Settings</h1>
      <p>
        Defaults for new previews, plus the config and undo journal shared with the
        <span class="mono">foldersorter</span> command line.
      </p>
    </div>
  </header>

  {#if error}
    <div class="banner error" role="alert">
      <Icon name="alert" size={15} />
      <div>
        <strong>Could not update settings</strong>
        <span>{error}</span>
      </div>
    </div>
  {/if}

  {#if saved && !dirty}
    <div class="banner ok" role="status">
      <Icon name="check" size={15} />
      <div>
        <strong>Defaults saved</strong>
        <span>New previews start with these choices.</span>
      </div>
    </div>
  {/if}

  <section class="card panel" aria-label="Sort defaults">
    <div class="panel-head">
      <div>
        <h2>Sort defaults</h2>
        <p>Used for the initial choices on the Sort screen, and by the CLI when no flags are given.</p>
      </div>
    </div>
    <div class="defaults">
      <label class="field">
        <span>Date source</span>
        <select class="select" bind:value={date} onchange={() => (saved = false)}>
          <option value="modified">Modified date</option>
          <option value="created">Created date</option>
          <option value="exif">EXIF capture date</option>
        </select>
      </label>
      <label class="field">
        <span>Duplicates</span>
        <select class="select" bind:value={duplicates} onchange={() => (saved = false)}>
          <option value="rename">Keep both — rename</option>
          <option value="skip">Skip duplicates</option>
          <option value="dedupe">Remove identical copies</option>
        </select>
      </label>
      <div class="panel-actions">
        <button class="btn primary" type="button" onclick={save} disabled={!dirty || saving}>
          <Icon name="check" size={15} />
          {saving ? "Saving…" : "Save defaults"}
        </button>
      </div>
    </div>
  </section>

  {#if info}
    <section class="card panel" aria-label="Shared files">
      <div class="panel-head">
        <div>
          <h2>Shared with the CLI</h2>
          <p>
            Set <span class="mono">FOLDERSORTER_CONFIG_DIR</span> in your environment to point both
            the app and the terminal at a different folder.
          </p>
        </div>
      </div>
      <dl class="kv">
        <div>
          <dt>Config file</dt>
          <dd class="mono">{info.configPath}</dd>
        </div>
        <div>
          <dt>Undo journal</dt>
          <dd class="mono">{info.journalPath}</dd>
        </div>
        <div>
          <dt>Data folder</dt>
          <dd class="mono">{info.dataDir}</dd>
        </div>
        <div>
          <dt>Version</dt>
          <dd>FolderSorter Desktop {info.version}</dd>
        </div>
      </dl>
    </section>

    <section class="card panel" aria-label="Ignore rules">
      <div class="panel-head">
        <div>
          <h2>Ignored names</h2>
          <p>
            {info.ignoreDefaults
              ? "Built-in defaults plus any extras from your config file."
              : "Only the patterns listed in your config file (built-in defaults disabled)."}
          </p>
        </div>
        <span class="badge">{info.ignore.length}</span>
      </div>
      {#if info.ignore.length === 0}
        <p class="muted empty-note">No ignore patterns.</p>
      {:else}
        <div class="chips">
          {#each info.ignore as pattern (pattern)}
            <span class="chip mono">{pattern}</span>
          {/each}
        </div>
      {/if}
    </section>

    <section class="card panel" aria-label="Extensions">
      <div class="panel-head">
        <div>
          <h2>Custom extensions</h2>
          <p>Extra file extensions mapped to a category folder in your config file.</p>
        </div>
        <span class="badge">{extensionRows.length}</span>
      </div>
      {#if extensionRows.length === 0}
        <p class="muted empty-note">No custom extensions — built-in file types are used.</p>
      {:else}
        <div class="chips">
          {#each extensionRows as [extension, category] (extension)}
            <span class="chip">
              <span class="mono">.{extension}</span>
              <span class="chip-arrow">→</span>
              {category}
            </span>
          {/each}
        </div>
      {/if}
    </section>
  {:else}
    <div class="card empty-state">
      <div class="empty-icon"><span class="spin"><Icon name="refresh" size={22} /></span></div>
      <h3>Loading settings…</h3>
    </div>
  {/if}
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
  }

  .panel-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }

  .panel-head h2 {
    font-size: 13px;
    font-weight: 650;
  }

  .panel-head p {
    margin-top: 2px;
    color: var(--text-2);
    font-size: 12px;
  }

  .defaults {
    display: flex;
    align-items: flex-end;
    gap: 12px;
  }

  .defaults .field {
    flex: none;
    width: 220px;
  }

  .panel-actions {
    margin-left: auto;
  }

  .kv {
    display: flex;
    flex-direction: column;
    gap: 0;
    margin: 0;
  }

  .kv > div {
    display: grid;
    grid-template-columns: 120px minmax(0, 1fr);
    gap: 12px;
    padding: 7px 0;
    font-size: 12px;
  }

  .kv > div + div {
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }

  .kv dt {
    color: var(--text-2);
    font-weight: 600;
  }

  .kv dd {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .empty-note {
    font-size: 12px;
  }

  @media (max-width: 760px) {
    .defaults {
      flex-wrap: wrap;
    }

    .defaults .field {
      flex: 1 1 200px;
      width: auto;
    }

    .panel-actions {
      width: 100%;
      margin-left: 0;
    }
  }
</style>
