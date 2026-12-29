<script lang="ts">
  import Section, { type Fact } from './Section.svelte';
  import { duration, plural } from './format';
  import { SERIOUS_ALERTS, STATES, alertText, folderName } from './labels';
  import { preferences } from './preferences.svelte';
  import { live } from './store.svelte';
  import { AGENTS } from './theme';
  import type { Worktree } from './types';
  import { view } from './view.svelte';

  const discreet = $derived(preferences.discreet);
  const facts = $derived.by((): Fact[] => {
    const worktrees = view.projects.flatMap((project) => project.worktrees);
    const alerted = worktrees.filter((worktree) => worktree.alerts.length > 0);
    const serious = alerted.some((tree) => tree.alerts.some((alert) => SERIOUS_ALERTS.includes(alert)));
    return [
      { text: plural(view.projects.length, 'projeto', 'projetos') },
      { text: plural(worktrees.length, 'pasta de trabalho', 'pastas de trabalho') },
      ...(alerted.length > 0
        ? [{
            text: plural(alerted.length, 'pede atenção', 'pedem atenção'),
            alert: serious ? 'critical' : 'warning',
          } as const]
        : []),
    ];
  });

  const users = (worktree: Worktree) =>
    live.sessions.filter((session) => worktree.sessions.includes(session.id));

  const age = (at: number) => duration(Math.max(0, Math.round((live.clock - at) / 1000)));

  function files({ newFiles, modifiedFiles }: NonNullable<Worktree['changes']>): string {
    return [
      newFiles > 0 ? plural(newFiles, 'arquivo novo', 'arquivos novos') : '',
      modifiedFiles > 0 ? plural(modifiedFiles, 'modificado', 'modificados') : '',
    ]
      .filter(Boolean)
      .join(' · ');
  }

  const isClean = (changes: NonNullable<Worktree['changes']>) =>
    Object.values(changes).every((count) => count === 0);
</script>

{#if view.projects.length > 0}
  <Section id="worktrees" title="Worktrees" {facts}>
    <div class="projects">
      {#each view.projects as project, index (project.directory)}
        <section class="card">
          <header>
            <h3 title={discreet ? undefined : project.directory}>
              {discreet ? `Projeto ${index + 1}` : project.name}
            </h3>
            {#if project.stashes > 0}
              <span>{plural(project.stashes, 'stash guardado', 'stashes guardados')}</span>
            {/if}
          </header>
          <table>
            <thead>
              <tr>
                <th>Pasta</th>
                <th>Em uso por</th>
                <th>Sem commit</th>
                <th>Commits</th>
                <th>Último commit</th>
              </tr>
            </thead>
            <tbody>
              {#each project.worktrees as worktree, position (worktree.directory)}
                <tr class={{ alerted: worktree.alerts.length > 0 }}>
                  <td>
                    {#if discreet}
                      <strong>Pasta {position + 1}</strong>
                    {:else}
                      <strong title={worktree.directory}>
                        {worktree.branch ?? (worktree.alerts.includes('missing') ? folderName(worktree.directory) : 'Sem branch')}
                      </strong>
                    {/if}
                    <small>
                      {worktree.isMain ? 'Pasta principal' : 'Worktree'}{discreet || worktree.isMain
                        ? ''
                        : ` · ${folderName(worktree.directory)}`}
                    </small>
                  </td>
                  <td>
                    {#each users(worktree) as session (session.id)}
                      <span class="user">
                        <i style:background={AGENTS[session.kind].color}></i>
                        {AGENTS[session.kind].name}
                        <small>{STATES[session.state].label.toLowerCase()}</small>
                      </span>
                    {:else}
                      <small>Sem sessão</small>
                    {/each}
                  </td>
                  <td>
                    {#if !worktree.changes}
                      <small>Sem leitura</small>
                    {:else if isClean(worktree.changes)}
                      <small>Nada pendente</small>
                    {:else}
                      <span class="lines">
                        +{worktree.changes.addedLines.toLocaleString('pt-BR')}
                        −{worktree.changes.removedLines.toLocaleString('pt-BR')}
                      </span>
                      <small>{files(worktree.changes)}</small>
                      {#if worktree.changes.conflicts > 0}
                        <small class="conflict">
                          <em>▲</em> {worktree.changes.conflicts} em conflito
                        </small>
                      {/if}
                    {/if}
                  </td>
                  <td>
                    {#if worktree.unpushed !== null}
                      <span>{worktree.unpushed > 0 ? `${worktree.unpushed} sem push` : 'Tudo enviado'}</span>
                    {/if}
                    {#if project.base && worktree.ahead !== null && worktree.behind !== null}
                      <small>
                        {worktree.ahead} à frente e {worktree.behind} atrás{discreet
                          ? ''
                          : ` de ${project.base}`}
                      </small>
                    {/if}
                  </td>
                  <td>{worktree.lastCommitAt ? `há ${age(worktree.lastCommitAt)}` : '—'}</td>
                </tr>
                {#each worktree.alerts as alert (alert)}
                  <tr class="alert">
                    <td colspan="5">
                      <em class={{ serious: SERIOUS_ALERTS.includes(alert) }}>▲</em>
                      {alertText(alert, worktree)}
                    </td>
                  </tr>
                {/each}
              {/each}
            </tbody>
          </table>
        </section>
      {/each}
    </div>
  </Section>
{/if}

<style>
  .projects {
    display: grid;
    /* Two columns at most, and one when each would be too narrow for the table. */
    grid-template-columns: repeat(auto-fit, minmax(min(100%, max(560px, (100% - 16px) / 2)), 1fr));
    align-items: start;
    gap: 16px;
  }
  header {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 6px;
  }
  header span {
    font-size: 13px;
    color: var(--ink-2);
  }
  h3 {
    font-size: 15px;
    font-weight: 600;
  }
  table {
    width: 100%;
    table-layout: fixed;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    padding: 6px 12px 6px 0;
    font-size: 12px;
    font-weight: 500;
    text-align: left;
    color: var(--ink-2);
  }
  th:first-child {
    width: 28%;
  }
  th:last-child {
    width: 14%;
  }
  td {
    padding: 8px 12px 8px 0;
    vertical-align: top;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }
  tr:not(.alert) td {
    border-top: 1px solid var(--hairline);
  }
  .alerted td {
    padding-bottom: 4px;
  }
  .alert td {
    padding-top: 0;
  }
  strong {
    font-weight: 500;
  }
  small {
    display: block;
    margin-top: 2px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .user {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 6px;
  }
  .user small {
    margin: 0;
  }
  .user i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .conflict {
    color: var(--ink);
  }
  em {
    font-style: normal;
    color: var(--warning);
  }
  .serious,
  .conflict em {
    color: var(--critical);
  }
</style>
