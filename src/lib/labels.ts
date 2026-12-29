import type {
  Checks, GithubFailure, GitOperation, McpStatus, PullRequest, Review, Session, SessionState, Worktree, WorktreeAlert,
} from './types';

const ACTIONS: Record<string, string> = {
  Bash: 'Rodando um comando',
  exec: 'Rodando um comando',
  Read: 'Lendo um arquivo',
  Edit: 'Editando um arquivo',
  Write: 'Escrevendo um arquivo',
  Agent: 'Trabalhando com um subagente',
  spawn_agent: 'Abrindo um subagente',
  wait_agent: 'Esperando um subagente',
  Skill: 'Carregando uma skill',
  WebSearch: 'Pesquisando na web',
  WebFetch: 'Lendo uma página',
  AskUserQuestion: 'Fazendo uma pergunta',
};

export const STATES: Record<SessionState, { label: string; color: string; icon: string }> = {
  working: { label: 'Trabalhando', color: 'var(--good)', icon: '●' },
  waiting: { label: 'Esperando você', color: 'var(--warning)', icon: '▲' },
  idle: { label: 'Parada', color: 'var(--ink-2)', icon: '○' },
};

export const MCP_STATES: Record<McpStatus, { label: string; color: string; icon: string }> = {
  connected: { label: 'Conectado', color: 'var(--good)', icon: '●' },
  connecting: { label: 'Conectando', color: 'var(--ink-2)', icon: '○' },
  failed: { label: 'Falhou', color: 'var(--critical)', icon: '▲' },
  closed: { label: 'Encerrado', color: 'var(--ink-2)', icon: '○' },
};

export function action(session: Session): string {
  if (session.state === 'idle') return 'Aguardando a próxima tarefa';
  if (session.state === 'waiting') return 'Precisa da sua resposta';
  if (!session.tool) return 'Pensando ou escrevendo';
  const mcp = /^mcp__(.+?)__(.+)$/.exec(session.tool);
  if (mcp) return `Usando o MCP ${serverName(mcp[1]!)}`;
  return ACTIONS[session.tool] ?? `Usando ${session.tool}`;
}

// "plugin-context7-context7" and "claude-ai-Slack" carry their origin in the name.
export function serverName(name: string): string {
  const parts = name.replaceAll('_', '-').replace(/^(plugin|claude-ai)-/, '').split('-');
  return parts.length === 2 && parts[0] === parts[1] ? parts[0]! : parts.join('-');
}

export const folderName = (path: string) => path.split('/').filter(Boolean).pop() ?? path;

export const modelName = (model: string) => model.replace(/^claude-/, '');

const OPERATIONS: Record<GitOperation, string> = {
  merge: 'Merge',
  rebase: 'Rebase',
  cherryPick: 'Cherry-pick',
  revert: 'Revert',
};

export function alertText(alert: WorktreeAlert, worktree: Worktree): string {
  switch (alert) {
    case 'sharedFolder':
      return 'Duas ou mais sessões trabalham aqui ao mesmo tempo. Uma pode sobrescrever a outra.';
    case 'conflict':
      return worktree.operation
        ? `${OPERATIONS[worktree.operation]} parado por conflito.`
        : 'Há arquivos em conflito.';
    case 'unfinished':
      return `${worktree.operation ? OPERATIONS[worktree.operation] : 'Operação'} em andamento, ainda não concluído.`;
    case 'atRisk':
      return 'Trabalho sem commit ou sem push, sem sessão aberta há mais de 1 hora.';
    case 'missing':
      return 'A pasta não existe mais, mas o Git ainda a registra.';
  }
}

export const SERIOUS_ALERTS: WorktreeAlert[] = ['sharedFolder', 'conflict'];

export const GITHUB_FAILURES: Record<GithubFailure, string> = {
  noGh: 'O gh não está instalado.',
  loggedOut: 'A conta não está mais no gh. Entre de novo com gh auth login.',
  noAccess: 'Esta conta não vê o repositório. Escolha outra em Editar espaços.',
  offline: 'Sem conexão com o GitHub.',
  failed: 'O GitHub não respondeu como esperado.',
};

export const CHECKS: Record<Checks, { label: string; color: string; icon: string }> = {
  passed: { label: 'CI passou', color: 'var(--good)', icon: '●' },
  failed: { label: 'CI falhou', color: 'var(--critical)', icon: '▲' },
  running: { label: 'CI rodando', color: 'var(--ink-2)', icon: '○' },
};

export const REVIEWS: Record<Review, { label: string; color: string; icon: string }> = {
  approved: { label: 'Aprovada', color: 'var(--good)', icon: '●' },
  changesRequested: { label: 'Mudanças pedidas', color: 'var(--warning)', icon: '▲' },
  required: { label: 'Esperando revisão', color: 'var(--ink-2)', icon: '○' },
};

export const needsWork = (pull: PullRequest) =>
  pull.checks === 'failed' || pull.review === 'changesRequested' || pull.conflicting === true;
