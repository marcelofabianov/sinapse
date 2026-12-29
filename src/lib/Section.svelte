<script lang="ts" module>
  /** A summary item. With an alert, it stays visible even when the section is closed. */
  export interface Fact {
    text: string;
    alert?: 'warning' | 'critical';
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import { preferences, savePreferences, type SectionId } from './preferences.svelte';

  let { id, title, facts, children }: {
    id: SectionId;
    title: string;
    facts: Fact[];
    children: Snippet;
  } = $props();

  function toggled(event: Event) {
    const { open } = event.currentTarget as HTMLDetailsElement;
    if (open === preferences.open[id]) return;
    preferences.open[id] = open;
    void savePreferences();
  }
</script>

<details open={preferences.open[id]} ontoggle={toggled}>
  <summary>
    <h2>{title}</h2>
    <p>
      {#each facts as fact, index (index)}
        <span>{#if fact.alert}<em style:color="var(--{fact.alert})">▲</em>&nbsp;{/if}{fact.text}</span>
      {/each}
    </p>
  </summary>
  <!-- Closed sections are not drawn, which also stops their animations. -->
  {#if preferences.open[id]}
    <div>{@render children()}</div>
  {/if}
</details>

<style>
  summary {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 14px;
    padding: 10px 16px;
    list-style: none;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 12px;
    cursor: pointer;
  }
  summary:hover {
    background: #161a26;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary::before {
    content: '';
    align-self: center;
    width: 6px;
    height: 6px;
    margin-right: -2px;
    border: solid var(--ink-2);
    border-width: 0 2px 2px 0;
    transform: rotate(-45deg);
  }
  details[open] > summary::before {
    transform: rotate(45deg);
  }
  h2 {
    font-size: 16px;
    font-weight: 600;
  }
  p {
    font-size: 13px;
    color: var(--ink-2);
    font-variant-numeric: tabular-nums;
  }
  span:not(:last-child)::after {
    content: ' ·\00a0';
  }
  em {
    font-style: normal;
  }
  div {
    padding-top: 16px;
  }
</style>
