<script lang="ts">
  import Dialog from '../../lib/components/Dialog.svelte';
  import { tagImage, errorMessage } from '../../lib/api';
  import { shortId } from '../../lib/format';
  import { data } from '../../lib/stores/data.svelte';
  import { toast } from '../../lib/stores/toasts.svelte';
  import type { ImageSummary } from '../../lib/types';

  let { image, onclose }: { image: ImageSummary; onclose: () => void } = $props();
  let repo = $state('');
  let tag = $state('latest');
  let error = $state('');

  async function submit(e: Event) {
    e.preventDefault();
    try {
      await tagImage(image.id, repo.trim(), tag.trim());
      toast('success', `Tagged ${repo.trim()}:${tag.trim()}`);
      void data.load('images');
      onclose();
    } catch (err) { error = errorMessage(err); }
  }
</script>

<Dialog title="Tag image" {onclose} width={420}>
  <form id="tag-form" onsubmit={submit}>
    <p class="note">Source: <span class="mono">{image.repoTags[0] ?? shortId(image.id)}</span></p>
    <div class="field"><label for="t-repo">Repository</label><input id="t-repo" type="text" bind:value={repo} placeholder="myorg/app" required spellcheck="false" /></div>
    <div class="field"><label for="t-tag">Tag</label><input id="t-tag" type="text" bind:value={tag} required spellcheck="false" /></div>
    {#if error}<p class="err-text" role="alert">{error}</p>{/if}
  </form>
  {#snippet footer()}
    <button class="btn" onclick={onclose}>Cancel</button>
    <button class="btn primary" type="submit" form="tag-form">Tag</button>
  {/snippet}
</Dialog>
