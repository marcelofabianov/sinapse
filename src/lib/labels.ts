import type { McpStatus, Session, SessionState } from './types';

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
