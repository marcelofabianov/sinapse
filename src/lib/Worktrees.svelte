<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import GithubBlock from './GithubBlock.svelte';
  import Section, { type Fact } from './Section.svelte';
  import { duration, plural } from './format';
  import {
    GITHUB_FAILURES, SERIOUS_ALERTS, STATES, alertText, folderName, needsWork,
  } from './labels';
  import { preferences } from './preferences.svelte';
  import { live } from './store.svelte';
  import { AGENTS } from './theme';
  import type { Project, Worktree } from './types';
  import { view } from './view.svelte';

  const discreet = $derived(preferences.discreet);
  const answer = (project: Project) =>
    live.github.projects.find((other) => other.directory === project.directory);
  const pullOf = (project: Project, worktree: Worktree) =>
    answer(project)?.repository?.branches.find((pull) => pull.branch === worktree.branch);

  const accounts = $derived(
    live.github.accounts.filter(({ login }) => !view.space || view.space.account === login),
  );
  const reviews = $derived(accounts.reduce((sum, account) => sum + account.reviewRequests, 0));
  const issues = $derived(accounts.reduce((sum, account) => sum + account.assignedIssues, 0));

  // The button waits for the next answer, or gives up if it never comes.
  let askedAt = $state(0);
  const refreshing = $derived(live.github.checkedAt < askedAt && live.clock - askedAt < 30_000);
  function refresh() {
    askedAt = Date.now();
    void invoke('refresh_github');
  }

  const facts = $derived.by((): Fact[] => {
    const worktrees = view.projects.flatMap((project) => project.worktrees);
    const alerted = view.projects.flatMap((project) =>
      project.worktrees.filter((worktree) => {
        const pull = pullOf(project, worktree);
        return worktree.alerts.length > 0 || (pull && needsWork(pull));
      }),
    );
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
      ...(reviews > 0
        ? [{
            text: plural(reviews, 'PR espera a sua revisão', 'PRs esperam a sua revisão'),
            alert: 'warning',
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
  <Section id="worktrees" title={accounts.length > 0 ? 'Worktrees e GitHub' : 'Worktrees'} {facts}>
    {#if accounts.length > 0}
      <div class="github">
        <span>{plural(reviews, 'PR espera a sua revisão', 'PRs esperam a sua revisão')}</span>
        <span>{plural(issues, 'issue atribuída a você', 'issues atribuídas a você')}</span>
        {#each accounts.filter((account) => account.error) as account (account.login)}
          <span><em>▲</em> {discreet ? '' : `${account.login}: `}{GITHUB_FAILURES[account.error!]}</span>
        {/each}
        <span>Consultado há {age(live.github.checkedAt)}</span>
        <button type="button" disabled={refreshing} onclick={refresh} aria-label="Atualizar o GitHub">
          {refreshing ? 'Atualizando…' : 'Atualizar'}
        </button>
      </div>
    {/if}
    <div class="projects">
      {#each view.projects as project, index (project.directory)}
        {const github = $derived(answer(project))}
        <section class="card">
          <header>
            <h3 title={discreet ? undefined : project.directory}>
              {discreet ? `Projeto ${index + 1}` : project.name}
            </h3>
          </header>
          <h4>
            Git
            {#if project.stashes > 0}
              <span>{plural(project.stashes, 'stash guardado', 'stashes guardados')}</span>
            {/if}
          </h4>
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
          {#if github}
            <GithubBlock {github} {project} {discreet} />
          {/if}
        </section>
      {/each}
    </div>
  </Section>
{/if}

<style>
  .github {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 16px;
    margin-bottom: 8px;
    font-size: 13px;
    color: var(--ink-2);
  }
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
  h4 {
    display: flex;
    justify-content: space-between;
    font-size: 13px;
    font-weight: 600;
  }
  h4 span {
    font-weight: 400;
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
