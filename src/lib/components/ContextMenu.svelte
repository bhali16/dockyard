<script lang="ts">
  import { hideMenu, menuState } from '../stores/dialogs.svelte';

  let el: HTMLDivElement | undefined = $state();
  let pos = $state({ x: 0, y: 0 });

  $effect(() => {
    if (!menuState.open || !el) return;
    const r = el.getBoundingClientRect();
    pos = { x: Math.max(4, Math.min(menuState.x, innerWidth - r.width - 4)), y: Math.max(4, Math.min(menuState.y, innerHeight - r.height - 4)) };
    el.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
  });

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.preventDefault(); hideMenu(); return; }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const btns = [...(el?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
    const i = btns.indexOf(document.activeElement as HTMLButtonElement);
    btns[(i + (e.key === 'ArrowDown' ? 1 : -1) + btns.length) % btns.length]?.focus();
  }
</script>

<svelte:window onpointerdown={(e) => { if (menuState.open && !el?.contains(e.target as Node)) hideMenu(); }} onblur={hideMenu} onresize={hideMenu} />

{#if menuState.open}
  <div class="menu" role="menu" tabindex="-1" bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px" onkeydown={key}>
    {#each menuState.items as it}
      {#if it.separator}
        <hr />
      {:else}
        {@const Icon = it.icon}
        <button role="menuitem" class:danger={it.danger} disabled={it.disabled} title={it.title} onclick={() => { hideMenu(); it.onclick?.(); }}>
          <span class="ic">{#if Icon}<Icon size={14} />{/if}</span>{it.label}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .menu { position: fixed; z-index: 90; min-width: 180px; padding: 4px; background: var(--bg-elev); border: 1px solid var(--border); border-radius: 8px; box-shadow: 0 6px 24px rgb(0 0 0 / .3); }
  button { display: flex; align-items: center; gap: 8px; width: 100%; padding: 5px 8px; background: none; border: 0; border-radius: 4px; cursor: pointer; text-align: left; }
  button:hover:not(:disabled), button:focus-visible { background: var(--bg-hover); outline: none; }
  button:disabled { opacity: .4; cursor: default; }
  button.danger { color: var(--red); }
  .ic { width: 14px; display: inline-flex; }
  hr { border: 0; border-top: 1px solid var(--border); margin: 4px 0; }
</style>
