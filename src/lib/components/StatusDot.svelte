<script lang="ts">
  let { color = 'gray', title = '' }: { color?: 'green' | 'yellow' | 'red' | 'gray'; title?: string } = $props();
</script>

<span class="dot {color}" {title} role="img" aria-label={title || color}></span>

<style>
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; flex: none; }
  .green { background: var(--green); } .yellow { background: var(--yellow); }
  .red { background: var(--red); } .gray { background: var(--gray); }
</style>
