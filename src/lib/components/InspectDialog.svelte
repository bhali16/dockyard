<script lang="ts">
  import Dialog from './Dialog.svelte';
  import InspectPane from './InspectPane.svelte';
  import { inspectState } from '../stores/dialogs.svelte';
  const t = $derived(inspectState.target);
</script>

{#if t}
  <Dialog title="Inspect: {t.title}" onclose={() => (inspectState.target = null)} width={760}>
    <div style="height:60vh;margin:-14px"><InspectPane kind={t.kind} id={t.id} /></div>
  </Dialog>
{/if}
