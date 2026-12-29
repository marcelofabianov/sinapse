<script lang="ts">
  import SpacesDialog from './SpacesDialog.svelte';
  import { plural } from './format';
  import { preferences, savePreferences } from './preferences.svelte';
  import { inSpace, type Space } from './spaces';
  import { live } from './store.svelte';
  import { AGENTS } from './theme';
  import { view } from './view.svelte';

  let spacesDialog = $state<HTMLDialogElement>();
  let noticesDialog = $state<HTMLDialogElement>();

  const waiting = (space: Space) =>
    inSpace(space, live.sessions, live.projects).sessions.some((s) => s.state === 'waiting');

  // Nothing disappears silently: what the space leaves out is still counted.
  const outside = $derived(live.sessions.filter((session) => !view.sessions.includes(session)));
  const outsideWaiting = $derived(outside.filter((s) => s.state === 'waiting').length);
  const unplaced = $derived(
    view.space
      ? (live.snapshot?.processes.agents ?? [])
          .filter((a) => a.processes > 0 && !live.sessions.some((s) => s.kind === a.kind))
          .map((agent) => AGENTS[agent.kind].name)
      : [],
  );

  function show(space: string | null) {
    preferences.space = space;
    void savePreferences();
  }

  function toggleDiscreet() {
    preferences.discreet = !preferences.discreet;
    void savePreferences();
  }
</script>

<div class="tools">
  {#if preferences.spaces.length > 0}
    <div class="spaces" role="group" aria-label="Espaço">
      <button type="button" aria-pressed={!view.space} onclick={() => show(null)}>Todos</button>
      {#each preferences.spaces as space (space.id)}
        <button type="button" aria-pressed={view.space?.id === space.id} onclick={() => show(space.id)}>
          {space.name}
          {#if waiting(space)}<em title="Há sessão esperando você">▲</em>{/if}
        </button>
      {/each}
    </div>
  {/if}
  <button type="button" onclick={() => spacesDialog?.showModal()}>
    {preferences.spaces.length > 0 ? 'Editar espaços' : 'Criar espaços'}
  </button>
  <button type="button" onclick={() => noticesDialog?.showModal()}>Avisos</button>
  <button type="button" aria-pressed={preferences.discreet} onclick={toggleDiscreet}>
    {preferences.discreet ? 'Mostrar títulos e pastas' : 'Ocultar títulos e pastas'}
  </button>
</div>

{#if outside.length > 0 || unplaced.length > 0}
  <p>
    {#if outside.length > 0}
      <span>{plural(outside.length, 'sessão fora deste espaço', 'sessões fora deste espaço')}</span>
    {/if}
    {#if outsideWaiting > 0}<span><em>▲</em> {outsideWaiting} esperando você</span>{/if}
    {#if unplaced.length > 0}
      <span>{unplaced.join(' e ')} em uso, sem pasta conhecida</span>
    {/if}
  </p>
{/if}

<SpacesDialog bind:dialog={spacesDialog} />

<dialog bind:this={noticesDialog} aria-labelledby="notices-title">
  <h3 id="notices-title">Avisar quando</h3>
  <p>Os avisos valem para todos os espaços.</p>
  <div onchange={savePreferences}>
    <label><input type="checkbox" bind:checked={preferences.waiting} /> uma sessão esperar por mim</label>
    <label><input type="checkbox" bind:checked={preferences.finished} /> uma tarefa longa terminar</label>
    <label><input type="checkbox" bind:checked={preferences.heat} /> a CPU ou a GPU passar de 90 °C</label>
    <label><input type="checkbox" bind:checked={preferences.sharedFolder} /> duas sessões usarem a mesma pasta</label>
    <label><input type="checkbox" bind:checked={preferences.quota} /> um limite de IA passar de 80% e de 95%</label>
    {#if preferences.spaces.some((space) => space.account)}
      <label><input type="checkbox" bind:checked={preferences.pullChecks} /> o CI de uma PR falhar</label>
      <label><input type="checkbox" bind:checked={preferences.pullReview} /> uma PR for aprovada ou pedirem mudanças</label>
      <label><input type="checkbox" bind:checked={preferences.pullConflict} /> uma PR ficar com conflito</label>
    {/if}
  </div>
  <footer><button type="button" onclick={() => noticesDialog?.close()}>Fechar</button></footer>
</dialog>

<style>
  .tools,
  .spaces {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .tools {
    margin-left: auto;
  }
  .spaces {
    gap: 2px;
    padding: 3px;
    background: var(--surface);
    border: 1px solid var(--hairline);
    border-radius: 11px;
  }
  .spaces button {
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink-2);
    border-color: transparent;
  }
  .spaces button:not([aria-pressed='true'], :hover) {
    background: none;
  }
  .spaces button[aria-pressed='true'] {
    color: var(--ink);
  }
  em {
    font-style: normal;
    color: var(--warning);
  }
  p {
    flex-basis: 100%;
    font-size: 13px;
    color: var(--ink-2);
  }
  span:not(:last-child)::after {
    content: ' ·\00a0';
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
    font-size: 13px;
  }
  dialog div {
    margin: 12px 0;
  }
  input {
    accent-color: #338ced;
  }
</style>
