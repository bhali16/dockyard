<script lang="ts">
  import { onMount } from 'svelte';
  import TopBar from './lib/components/TopBar.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Toasts from './lib/components/Toasts.svelte';
  import ContextMenu from './lib/components/ContextMenu.svelte';
  import ConfirmDialog from './lib/components/ConfirmDialog.svelte';
  import InspectDialog from './lib/components/InspectDialog.svelte';
  import EmptyState from './lib/components/EmptyState.svelte';
  import { app, connState, reconnect } from './lib/stores/app.svelte';
  import { data } from './lib/stores/data.svelte';
  import { startLive } from './lib/stores/live.svelte';
  import ContainersView from './features/containers/ContainersView.svelte';
  import ComposeView from './features/compose/ComposeView.svelte';
  import ImagesView from './features/images/ImagesView.svelte';
  import VolumesView from './features/volumes/VolumesView.svelte';
  import NetworksView from './features/networks/NetworksView.svelte';
  import BuildsView from './features/builds/BuildsView.svelte';
  import CleanupView from './features/cleanup/CleanupView.svelte';
  import SettingsDialog from './features/settings/SettingsDialog.svelte';

  onMount(() => { void startLive(); });

  const conn = $derived(connState());
  let retrying = $state(false);
  async function retry() { retrying = true; await reconnect(); if (app.status?.connected) { data.reloadLoaded(); data.ensure('containers', 'disk'); } retrying = false; }

  // Load what the current view needs once connected.
  $effect(() => {
    if (conn !== 'connected') return;
    const v = app.view;
    if (v.startsWith('containers:')) data.ensure('containers');
    else if (v === 'compose') data.ensure('containers', 'compose');
    else if (v === 'images') data.ensure('images');
    else if (v === 'volumes') data.ensure('volumes');
    else if (v === 'networks') data.ensure('networks', 'containers');
    data.ensure('disk');
  });
</script>

<div class="app">
  <TopBar />
  <div class="body">
    <Sidebar />
    <main>
      {#if conn === 'loading'}
        <EmptyState title="Connecting to Docker…" />
      {:else if conn === 'permission_denied'}
        <EmptyState title="Permission denied" text={`Dockyard cannot access the Docker socket at ${app.status?.endpoint ?? ''}.\n\nAdd your user to the "docker" group and log out and back in. Do not chmod the socket, and never run this app as root. Access to the Docker socket is root-equivalent on a rootful daemon.\n\n${app.status?.error?.message ?? ''}`}>
          <button class="btn primary" onclick={retry} disabled={retrying}>Retry</button>
        </EmptyState>
      {:else if conn === 'disconnected'}
        <EmptyState title="Docker is not reachable" text={`Could not connect to ${app.status?.endpoint ?? 'the Docker endpoint'}.\n${app.status?.error?.message ?? ''}\n\nMake sure the Docker daemon is running, or set a socket path in Settings.`}>
          <div style="display:flex;gap:8px">
            <button class="btn primary" onclick={retry} disabled={retrying}>Retry</button>
            <button class="btn" onclick={() => (app.showSettings = true)}>Settings</button>
          </div>
        </EmptyState>
      {:else if app.view.startsWith('containers:')}<ContainersView />
      {:else if app.view === 'compose'}<ComposeView />
      {:else if app.view === 'images'}<ImagesView />
      {:else if app.view === 'volumes'}<VolumesView />
      {:else if app.view === 'networks'}<NetworksView />
      {:else if app.view === 'builds'}<BuildsView />
      {:else if app.view === 'cleanup'}<CleanupView />
      {:else}<ContainersView />{/if}
    </main>
  </div>
</div>

<ContextMenu />
<ConfirmDialog />
<InspectDialog />
<Toasts />
{#if app.showSettings}<SettingsDialog />{/if}

<style>
  .app { display: flex; flex-direction: column; height: 100%; }
  .body { display: flex; flex: 1; min-height: 0; }
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
</style>
