<script lang="ts">
  import { onMount } from "svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import Icon from "./components/Icon.svelte";
  import SortScreen from "./screens/SortScreen.svelte";
  import UsageScreen from "./screens/UsageScreen.svelte";
  import HistoryScreen from "./screens/HistoryScreen.svelte";
  import SettingsScreen from "./screens/SettingsScreen.svelte";
  import { errorMessage, getAppInfo, isMock, type AppInfo, type Screen } from "./lib/api";

  let screen = $state<Screen>("sort");
  let info = $state<AppInfo | null>(null);
  let bootError = $state<string | null>(null);

  onMount(async () => {
    try {
      info = await getAppInfo();
    } catch (cause) {
      bootError = errorMessage(cause);
    }
  });
</script>

<div class="shell">
  <Sidebar
    active={screen}
    onNavigate={(next) => (screen = next)}
    version={info?.version ?? ""}
    mock={isMock}
  />

  <main class="workspace">
    {#if bootError}
      <div class="banner error boot-error" role="alert">
        <Icon name="alert" size={15} />
        <div>
          <strong>Could not load FolderSorter settings</strong>
          <span>{bootError}</span>
        </div>
      </div>
    {/if}

    <div hidden={screen !== "sort"}>
      <SortScreen {info} onOpenHistory={() => (screen = "history")} />
    </div>
    <div hidden={screen !== "usage"}>
      <UsageScreen active={screen === "usage"} />
    </div>
    <div hidden={screen !== "history"}>
      <HistoryScreen active={screen === "history"} />
    </div>
    <div hidden={screen !== "settings"}>
      <SettingsScreen {info} onInfo={(next) => (info = next)} />
    </div>
  </main>
</div>

<style>
  .shell {
    display: flex;
    height: 100%;
    overflow: hidden;
  }

  .workspace {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
  }

  .boot-error {
    margin: 16px 24px 0;
  }
</style>
