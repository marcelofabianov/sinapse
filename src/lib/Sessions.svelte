<script lang="ts">
  import AgentCard from './AgentCard.svelte';
  import McpPanel from './McpPanel.svelte';
  import SessionCard from './SessionCard.svelte';
  import { plural } from './format';
  import { preferences, savePreferences } from './preferences.svelte';
  import { live } from './store.svelte';
  import type { SessionState } from './types';

  const ORDER: SessionState[] = ['waiting', 'working', 'idle'];

  let now = $state(Date.now());
  $effect(() => {
    const clock = setInterval(() => (now = Date.now()), 1_000);
    return () => clearInterval(clock);
  });

  const sessions = $derived(
    live.sessions.toSorted((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state)),
  );
  // Tools that are running but whose sessions Sinapse cannot read yet.
  const others = $derived(
    live.snapshot?.processes.agents.filter(
      (agent) => agent.processes > 0 && !sessions.some((session) => session.kind === agent.kind),
    ) ?? [],
  );
  const summary = $derived.by(() => {
    const count = (state: SessionState) => sessions.filter((s) => s.state === state).length;
    const subagents = sessions.reduce((sum, session) => sum + session.subagentsActive, 0);
    const skills = new Set(sessions.flatMap((session) => session.skills)).size;
    return [
      plural(sessions.length, 'sessão', 'sessões'),
      `${count('working')} trabalhando`,
      count('waiting') > 0 ? `${count('waiting')} esperando você` : '',
      plural(subagents, 'subagente ativo', 'subagentes ativos'),
      plural(skills, 'skill usada', 'skills usadas'),
    ].filter(Boolean);
  });

  function toggleDiscreet() {
    preferences.discreet = !preferences.discreet;
    void savePreferences();
  }
</script>

<div class="bar">
  <h2>Sessões de IA</h2>
  <p>{summary.join(' · ')}</p>
  <button type="button" aria-pressed={preferences.discreet} onclick={toggleDiscreet}>
    {preferences.discreet ? 'Mostrar títulos e pastas' : 'Ocultar títulos e pastas'}
  </button>
</div>

<fieldset onchange={savePreferences}>
  <legend>Avisar quando</legend>
  <label><input type="checkbox" bind:checked={preferences.waiting} /> uma sessão esperar por mim</label>
  <label><input type="checkbox" bind:checked={preferences.finished} /> uma tarefa longa terminar</label>
  <label><input type="checkbox" bind:checked={preferences.heat} /> a CPU ou a GPU passar de 90 °C</label>
</fieldset>

<div class="grid">
  {#each sessions as session (session.id)}
    <SessionCard {session} {now} discreet={preferences.discreet} />
  {/each}
  {#each others as agent (agent.kind)}
    <AgentCard {agent} />
  {/each}
</div>
{#if sessions.length + others.length === 0}
  <p class="card">Nenhuma IA aberta agora. Abra o Claude ou o Codex num terminal e a sessão aparece aqui.</p>
{/if}

<McpPanel {sessions} />

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 16px;
    margin-top: 8px;
  }
  h2 {
    font-size: 17px;
    font-weight: 600;
  }
  .bar p {
    font-size: 13px;
    color: var(--ink-2);
  }
  .bar button {
    margin-left: auto;
  }
  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 20px;
    padding: 0;
    border: none;
    font-size: 13px;
  }
  legend {
    float: left;
    margin-right: 20px;
    color: var(--ink-2);
  }
  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  input {
    accent-color: #338ced;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
    align-items: start;
    gap: 16px;
  }
  .grid:empty {
    display: none;
  }
</style>
