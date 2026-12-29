<script lang="ts">
  import type { Snippet } from 'svelte';
  import { HEAT_COLOR, HEAT_LABEL, type Heat } from './theme';

  let {
    title,
    value,
    detail,
    heat = 'normal',
    children,
  }: { title: string; value: string; detail: string; heat?: Heat; children: Snippet } = $props();
</script>

<section class="card">
  <header>
    <h2>{title}</h2>
    {#if heat !== 'normal'}
      <span class="heat"><i style:color={HEAT_COLOR[heat]}>▲</i> {HEAT_LABEL[heat]}</span>
    {/if}
  </header>
  <strong>{value}</strong>
  <p>{detail}</p>
  {@render children()}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  header {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  h2 {
    font-size: 13px;
    font-weight: 500;
    color: var(--ink-2);
  }
  .heat {
    font-size: 12px;
  }
  .heat i {
    font-style: normal;
  }
  strong {
    font-size: 28px;
    font-weight: 600;
    line-height: 1.15;
    letter-spacing: -0.02em;
    white-space: nowrap;
  }
  p {
    font-size: 12px;
    color: var(--ink-2);
    padding-bottom: 8px;
    font-variant-numeric: tabular-nums;
  }
</style>
