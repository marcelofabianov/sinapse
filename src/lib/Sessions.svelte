<script lang="ts">
  import AgentCard from './AgentCard.svelte';
  import Section, { type Fact } from './Section.svelte';
  import SessionCard from './SessionCard.svelte';
  import { plural } from './format';
  import { preferences } from './preferences.svelte';
  import { live } from './store.svelte';
  import type { SessionState } from './types';
  import { view } from './view.svelte';

  const ORDER: SessionState[] = ['waiting', 'working', 'idle'];

  const sessions = $derived(
    view.sessions.toSorted((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state)),
  );
  // Tools that are running but whose sessions Sinapse cannot read yet. Their
  // folder is unknown, so they belong to no space.
  const others = $derived(
    view.space
      ? []
      : (live.snapshot?.processes.agents ?? []).filter(
          (agent) => agent.processes > 0 && !sessions.some((session) => session.kind === agent.kind),
        ),
  );
  const facts = $derived.by((): Fact[] => {
    const count = (state: SessionState) => sessions.filter((s) => s.state === state).length;
    const subagents = sessions.reduce((sum, session) => sum + session.subagentsActive, 0);
    return [
      { text: plural(sessions.length, 'sessão', 'sessões') },
      { text: `${count('working')} trabalhando` },
      ...(count('waiting') > 0
        ? [{ text: `${count('waiting')} esperando você`, alert: 'warning' } as const]
        : []),
      ...(subagents > 0 ? [{ text: plural(subagents, 'subagente ativo', 'subagentes ativos') }] : []),
    ];
  });
</script>

<Section id="sessions" title="Sessões de IA" {facts}>
  {#if sessions.length + others.length === 0}
    <p class="card">
      {view.space
        ? `Nenhuma sessão aberta em ${view.space.name}.`
        : 'Nenhuma IA aberta agora. Abra o Claude ou o Codex num terminal e a sessão aparece aqui.'}
    </p>
  {:else}
    <div>
      {#each sessions as session (session.id)}
        <SessionCard {session} now={live.clock} discreet={preferences.discreet} />
      {/each}
      {#each others as agent (agent.kind)}
        <AgentCard {agent} />
      {/each}
    </div>
  {/if}
</Section>

<style>
  div {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
    align-items: start;
    gap: 16px;
  }
</style>
