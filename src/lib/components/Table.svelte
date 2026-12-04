<script module lang="ts">
  export interface Column { key: string; label: string; width?: string }
</script>

<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';
  import { Ellipsis } from 'lucide-svelte';

  let { rows, rowKey, columns, cell, selected = $bindable(new Set<string>()), onopen, ondelete, onmenu, onchange }: {
    rows: T[];
    rowKey: (r: T) => string;
    columns: Column[];
    cell: Snippet<[T, string]>;
    selected?: Set<string>;
    onopen?: (r: T) => void;
    ondelete?: (rows: T[]) => void;
    onmenu?: (rows: T[], x: number, y: number) => void;
    onchange?: () => void;
  } = $props();

  let body: HTMLDivElement | undefined = $state();
  let cursor = $state<string | null>(null);
  let anchor: string | null = null;
  const keys = $derived(rows.map(rowKey));
  const cols = $derived(columns.map((c) => c.width ?? 'minmax(0,1fr)').join(' ') + ' 34px');
  const selectedRows = () => rows.filter((r) => selected.has(rowKey(r)));

  function select(key: string, mod: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }) {
    if (mod.shiftKey && anchor && keys.includes(anchor)) {
      const a = keys.indexOf(anchor), b = keys.indexOf(key);
      selected = new Set(keys.slice(Math.min(a, b), Math.max(a, b) + 1));
    } else if (mod.ctrlKey || mod.metaKey) {
      const s = new Set(selected);
      if (!s.delete(key)) s.add(key);
      selected = s; anchor = key;
    } else { selected = new Set([key]); anchor = key; }
    cursor = key;
    onchange?.();
  }

  function onkey(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('button, a, input')) return;
    const i = cursor ? keys.indexOf(cursor) : -1;
    const mod = { ctrlKey: false, metaKey: false, shiftKey: e.shiftKey };
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const n = Math.min(keys.length - 1, Math.max(0, i + (e.key === 'ArrowDown' ? 1 : -1)));
      if (keys[n] !== undefined) select(keys[n], mod);
    } else if (e.key === 'Home' || e.key === 'End') {
      e.preventDefault();
      const k = e.key === 'Home' ? keys[0] : keys[keys.length - 1];
      if (k !== undefined) select(k, mod);
    } else if (e.key === 'Enter' && i >= 0) { e.preventDefault(); onopen?.(rows[i]); }
    else if (e.key === 'Delete' && selected.size) { e.preventDefault(); ondelete?.(selectedRows()); }
    else if ((e.ctrlKey || e.metaKey) && e.key === 'a') { e.preventDefault(); selected = new Set(keys); onchange?.(); }
    else if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) {
      e.preventDefault();
      const el = cursor ? body?.querySelector<HTMLElement>(`[data-key="${CSS.escape(cursor)}"]`) : null;
      const r = el?.getBoundingClientRect();
      if (r && selected.size) onmenu?.(selectedRows(), r.left + 40, r.bottom);
    }
  }

  function ctx(e: MouseEvent, key: string) {
    e.preventDefault();
    if (!selected.has(key)) select(key, { ctrlKey: false, metaKey: false, shiftKey: false });
    onmenu?.(selectedRows(), e.clientX, e.clientY);
  }

  function dots(e: MouseEvent, key: string) {
    e.stopPropagation();
    if (!selected.has(key)) select(key, { ctrlKey: false, metaKey: false, shiftKey: false });
    const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
    onmenu?.(selectedRows(), b.right - 4, b.bottom + 2);
  }

  // Drop selections for rows that disappeared.
  $effect(() => {
    const set = new Set(keys);
    if ([...selected].some((k) => !set.has(k))) { selected = new Set([...selected].filter((k) => set.has(k))); onchange?.(); }
  });
  $effect(() => {
    if (cursor) body?.querySelector(`[data-key="${CSS.escape(cursor)}"]`)?.scrollIntoView({ block: 'nearest' });
  });
</script>

<div class="table" role="grid" style:--cols={cols}>
  <div class="head" role="row">
    {#each columns as c (c.key)}<div role="columnheader">{c.label}</div>{/each}
    <div></div>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="body" bind:this={body} tabindex="0" role="rowgroup" onkeydown={onkey}>
    {#each rows as r (rowKey(r))}
      {@const key = rowKey(r)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="row" role="row" tabindex="-1" aria-selected={selected.has(key)} class:selected={selected.has(key)} class:cursor={cursor === key}
        data-key={key} onclick={(e) => select(key, e)} ondblclick={() => onopen?.(r)} oncontextmenu={(e) => ctx(e, key)}>
        {#each columns as c (c.key)}<div class="cell" role="gridcell">{@render cell(r, c.key)}</div>{/each}
        <div class="cell act" role="gridcell">
          {#if onmenu}<button class="btn icon ghost" aria-label="Actions" title="Actions" onclick={(e) => dots(e, key)}><Ellipsis size={14} /></button>{/if}
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .table { display: flex; flex-direction: column; min-height: 0; flex: 1; min-width: 0; }
  .head, .row { display: grid; grid-template-columns: var(--cols); align-items: center; column-gap: 10px; padding: 0 8px 0 12px; }
  .head { height: 28px; color: var(--text-muted); font-size: 12px; border-bottom: 1px solid var(--border); background: var(--bg-elev); flex: none; }
  .body { overflow: auto; flex: 1; outline: none; }
  .row { height: var(--row-h); border-bottom: 1px solid color-mix(in srgb, var(--border) 50%, transparent); cursor: default; user-select: none; }
  .row:hover { background: var(--bg-hover); }
  .row.selected { background: var(--bg-selected); }
  .body:focus-visible .row.cursor { box-shadow: inset 2px 0 0 var(--accent); }
  .cell { min-width: 0; display: flex; align-items: center; gap: 6px; overflow: hidden; white-space: nowrap; }
  .cell :global(> *) { min-width: 0; }
  .act { justify-content: flex-end; }
  .row:not(:hover):not(.selected) .act :global(.btn) { opacity: .55; }
</style>
