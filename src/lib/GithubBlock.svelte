<script lang="ts">
  import { plural } from './format';
  import { CHECKS, GITHUB_FAILURES, REVIEWS } from './labels';
  import type { GithubReport, Project, PullRequest } from './types';

  let { github, project, discreet }: {
    github: GithubReport['projects'][number];
    project: Project;
    discreet: boolean;
  } = $props();

  const repository = $derived(github.repository);

  // Hidden names use the same numbers as the folders in the Git block.
  const branchName = (pull: PullRequest) =>
    discreet
      ? `Pasta ${project.worktrees.findIndex((tree) => tree.branch === pull.branch) + 1}`
      : pull.branch;

  const marks = (pull: PullRequest) => [
    ...(pull.checks ? [CHECKS[pull.checks]] : []),
    ...(pull.review ? [REVIEWS[pull.review]] : []),
    ...(pull.conflicting
      ? [{ label: 'Conflito com a base', color: 'var(--critical)', icon: '▲' }]
      : []),
  ];
</script>

<div class="block">
  <h4>GitHub</h4>
  {#if repository}
    <p>
      <span>{plural(repository.pullRequests, 'PR aberta', 'PRs abertas')}</span>
      <span>{plural(repository.issues, 'issue aberta', 'issues abertas')}</span>
      {#if repository.release}<span>Versão {repository.release}</span>{/if}
      {#if repository.checks}
        <span>
          <em style:color={CHECKS[repository.checks].color}>{CHECKS[repository.checks].icon}</em>
          {CHECKS[repository.checks].label} na branch principal
        </span>
      {/if}
      {#if repository.securityAlerts > 0}
        <span>
          <em>▲</em>
          {plural(repository.securityAlerts, 'alerta de segurança', 'alertas de segurança')}
        </span>
      {/if}
    </p>
    {#if repository.branches.length > 0}
      <ul>
        {#each repository.branches as pull (pull.number)}
          <li>
            <div>
              <strong>PR nº {pull.number}</strong>
              <small>{branchName(pull)}{pull.draft ? ' · rascunho' : ''}</small>
            </div>
            <div class="marks">
              {#each marks(pull) as mark (mark.label)}
                <span><em style:color={mark.color}>{mark.icon}</em> {mark.label}</span>
              {/each}
              {#if pull.openThreads > 0}
                <span>{plural(pull.openThreads, 'conversa aberta', 'conversas abertas')}</span>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    {:else}
      <p>Nenhuma PR aberta para as branches acima.</p>
    {/if}
  {:else if github.error}
    <p><span><em>▲</em> {GITHUB_FAILURES[github.error]}</span></p>
  {/if}
</div>

<style>
  .block {
    margin-top: 10px;
    padding-top: 14px;
    border-top: 2px solid var(--track);
  }
  h4 {
    font-size: 13px;
    font-weight: 600;
  }
  p,
  .marks {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    font-size: 13px;
  }
  p {
    margin-top: 6px;
    color: var(--ink-2);
  }
  ul {
    margin-top: 8px;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: 28% 1fr;
    gap: 12px;
    padding: 8px 0;
    font-size: 13px;
    border-top: 1px solid var(--hairline);
  }
  strong {
    font-weight: 500;
  }
  small {
    display: block;
    margin-top: 2px;
    font-size: 12px;
    color: var(--ink-2);
    overflow-wrap: anywhere;
  }
  em {
    font-style: normal;
    color: var(--warning);
  }
</style>
