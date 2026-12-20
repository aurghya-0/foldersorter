<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { Screen } from "../lib/api";

  let {
    active,
    onNavigate,
    version,
    mock,
  }: {
    active: Screen;
    onNavigate: (screen: Screen) => void;
    version: string;
    mock: boolean;
  } = $props();

  const mainItems: { id: Screen; label: string; icon: string }[] = [
    { id: "sort", label: "Sort", icon: "sort" },
    { id: "usage", label: "Usage", icon: "usage" },
    { id: "history", label: "History", icon: "history" },
  ];
</script>

<aside class="sidebar">
  <div class="brand">
    <img src="/icon.png" alt="" width="26" height="26" />
    <div class="brand-text">
      <strong>FolderSorter</strong>
      <span>{version ? `v${version}` : "desktop"}</span>
    </div>
  </div>

  <nav aria-label="Sections">
    {#each mainItems as item (item.id)}
      <button
        type="button"
        class={active === item.id ? "active" : ""}
        onclick={() => onNavigate(item.id)}
      >
        <Icon name={item.icon} size={16} />
        <span>{item.label}</span>
      </button>
    {/each}
  </nav>

  <div class="sidebar-bottom">
    {#if mock}
      <div class="preview-note">Preview mode<br />demo data</div>
    {/if}
    <nav aria-label="Settings">
      <button
        type="button"
        class={active === "settings" ? "active" : ""}
        onclick={() => onNavigate("settings")}
      >
        <Icon name="settings" size={16} />
        <span>Settings</span>
      </button>
    </nav>
  </div>
</aside>

<style>
  .sidebar {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 14px;
    width: 196px;
    padding: 14px 10px 12px;
    background: var(--sidebar);
    border-right: 1px solid var(--border);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 2px 6px 6px;
  }

  .brand img {
    border-radius: 6px;
  }

  .brand-text {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
  }

  .brand-text strong {
    font-size: 13px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }

  .brand-text span {
    color: var(--text-3);
    font-size: 10.5px;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  nav button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 31px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-2);
    font-size: 12.5px;
    font-weight: 550;
    text-align: left;
    cursor: pointer;
    transition:
      background 0.12s ease,
      color 0.12s ease;
  }

  nav button:hover {
    background: var(--hover);
    color: var(--text);
  }

  nav button:focus-visible {
    outline: none;
    box-shadow: var(--focus-ring);
  }

  nav button.active {
    background: var(--accent-soft);
    color: var(--accent-soft-text);
    font-weight: 650;
  }

  .sidebar-bottom {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: auto;
  }

  .preview-note {
    padding: 6px 8px;
    border: 1px dashed var(--border-strong);
    border-radius: 6px;
    color: var(--text-3);
    font-size: 10.5px;
    line-height: 1.3;
    text-align: center;
  }
</style>
