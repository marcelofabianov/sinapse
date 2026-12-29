<script lang="ts">
  import SessionControls from './SessionControls.svelte';
  import { bytes, compact, duration, percent, plural } from './format';
  import { STATES, action, folderName, modelName } from './labels';
  import { live } from './store.svelte';
  import { AGENTS } from './theme';
  import type { Session } from './types';

  let { session, now, discreet }: { session: Session; now: number; discreet: boolean } = $props();

  // In a linked worktree, the project says more than the folder name.
  const worktreeOf = $derived(
    live.projects.find((project) =>
      project.worktrees.some((tree) => !tree.isMain && tree.sessions.includes(session.id)),
    )?.name,
  );
  const state = $derived(STATES[session.state]);
  const elapsed = $derived(
    session.stateSince ? duration(Math.max(0, Math.round((now - session.stateSince) / 1000))) : '',
  );
  const contextPercent = $derived(
    session.contextTokens !== null && session.contextWindow
      ? Math.min((session.contextTokens / session.contextWindow) * 100, 100)
      : null,
  );
  // Limits stay visible with the details closed: they explain a slow session.
  const active = $derived(
    [
      session.limits.economy ? 'econômico' : '',
      session.limits.cpuPercent || session.limits.memoryBytes ? 'limitada' : '',
    ].filter(Boolean),
  );
  const connected = $derived(session.mcp?.filter((server) => server.status === 'connected').length);
  const subagents = $derived(
    session.subagentsActive > 0
      ? `${session.subagentsActive} de ${session.subagentsTotal} ativos`
      : `${session.subagentsTotal}`,
  );
</script>

<section class={['card', { idle: session.state === 'idle' }]}>
  <header>
    <h3><i style:background={AGENTS[session.kind].color}></i>{AGENTS[session.kind].name}</h3>
    <span class="state">
      <em style:color={state.color}>{state.icon}</em>
      {state.label}{elapsed ? ` há ${elapsed}` : ''}
    </span>
  </header>

  {#if discreet}
    <p class="title">Detalhes ocultos</p>
  {:else}
    <p class="title" title={session.title}>{session.title ?? 'Sem título'}</p>
    <p class="place" title={session.directory}>
      {worktreeOf ? `Worktree de ${worktreeOf}` : folderName(session.directory)}{session.branch
        ? ` · ${session.branch}`
        : ''}
    </p>
  {/if}
  <p class="action">
    {action(session)}{session.subagentsActive > 0
      ? ` · ${plural(session.subagentsActive, 'subagente ativo', 'subagentes ativos')}`
      : ''}
  </p>
  <p class="context">
    <span>Contexto</span>
    <span>
      {session.contextTokens === null ? '—' : compact(session.contextTokens)}{contextPercent === null
        ? ''
        : ` (${percent(Math.round(contextPercent))})`}
    </span>
  </p>
  {#if contextPercent !== null}
    <div class="bar" aria-hidden="true"><b style:width="{contextPercent}%"></b></div>
  {/if}

  <details>
    <summary>{['Detalhes e controles', ...active].join(' · ')}</summary>
    <dl>
      <dt>Modelo</dt>
      <dd>{session.model ? modelName(session.model) : '—'}{session.effort ? ` · ${session.effort}` : ''}</dd>
      <dt>Tokens gerados</dt><dd>{compact(session.outputTokens)}</dd>
      <dt>Subagentes</dt><dd>{subagents}</dd>
      {#if session.mcp}
        <dt>MCP conectados</dt><dd>{connected} de {session.mcp.length}</dd>
      {/if}
      {#if session.limitPercent !== null}
        <dt>Limite da conta</dt><dd>{percent(Math.round(session.limitPercent))}</dd>
      {/if}
      <dt>CPU e memória</dt><dd>{percent(session.usage.cpu)} · {bytes(session.usage.memory)}</dd>
      <dt>Skills</dt><dd>{session.skills.length}</dd>
    </dl>
    {#if session.skills.length > 0}<p class="skills">{session.skills.join(', ')}</p>{/if}
    <SessionControls {session} {discreet} />
  </details>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .idle {
    background: none;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 4px 8px;
    margin-bottom: 6px;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
  em {
    font-style: normal;
  }
  .state,
  .place,
  dt,
  summary,
  .skills {
    font-size: 12px;
    color: var(--ink-2);
  }
  .title,
  .place {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title {
    font-size: 15px;
    font-weight: 500;
  }
  .action {
    font-size: 13px;
    margin: 6px 0;
  }
  .context {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    color: var(--ink-2);
    font-variant-numeric: tabular-nums;
  }
  .bar {
    height: 4px;
    overflow: hidden;
    background: var(--track);
    border-radius: 2px;
  }
  .bar b {
    display: block;
    height: 100%;
    background: #338ced;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    font-size: 13px;
    margin-top: 10px;
  }
  dd {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  details {
    margin-top: 8px;
  }
  .skills {
    margin-top: 4px;
    line-height: 1.5;
  }
</style>
