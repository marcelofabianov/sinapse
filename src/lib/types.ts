// Mirrors src-tauri/src/metrics.
export type AgentKind = 'gemini' | 'claude' | 'codex' | 'ollama' | 'opencode';

export interface Usage {
  cpu: number;
  memory: number;
  processes: number;
}

export interface AgentUsage extends Usage {
  kind: AgentKind;
  sessions: number;
  longestSeconds: number;
}

export interface Snapshot {
  cpu: {
    name: string;
    usage: number;
    cores: number[];
    frequencyMhz: number;
    temperature: number | null;
  };
  memory: { used: number; total: number; swapUsed: number };
  gpu: {
    usage: number;
    vramUsed: number;
    vramTotal: number;
    temperature: number | null;
    watts: number | null;
    wattsLimit: number | null;
    fanRpm: number | null;
  } | null;
  disk: {
    readPerSecond: number;
    writtenPerSecond: number;
    used: number;
    total: number;
    temperature: number | null;
  };
  network: { receivedPerSecond: number; sentPerSecond: number };
  processes: { agents: AgentUsage[]; own: Usage };
  processesUpdated: boolean;
}

export type SessionState = 'working' | 'waiting' | 'idle';
export type McpStatus = 'connecting' | 'connected' | 'failed' | 'closed';

export interface McpServer {
  name: string;
  status: McpStatus;
  calls: number;
}

export interface Limits {
  economy: boolean;
  cpuPercent: number | null;
  memoryBytes: number | null;
}

export interface Session {
  id: string;
  kind: AgentKind;
  pid: number;
  state: SessionState;
  stateSince: number | null;
  directory: string;
  title: string | null;
  branch: string | null;
  model: string | null;
  effort: string | null;
  tool: string | null;
  contextTokens: number | null;
  contextWindow: number | null;
  outputTokens: number;
  limitPercent: number | null;
  skills: string[];
  subagentsActive: number;
  subagentsTotal: number;
  mcp: McpServer[] | null;
  usage: Usage;
  limits: Limits;
}

export type WorktreeAlert = 'sharedFolder' | 'conflict' | 'unfinished' | 'atRisk' | 'missing';
export type GitOperation = 'merge' | 'rebase' | 'cherryPick' | 'revert';

export interface Worktree {
  directory: string;
  isMain: boolean;
  branch: string | null;
  sessions: string[];
  changes: {
    addedLines: number;
    removedLines: number;
    newFiles: number;
    modifiedFiles: number;
    conflicts: number;
  } | null;
  operation: GitOperation | null;
  unpushed: number | null;
  ahead: number | null;
  behind: number | null;
  lastCommitAt: number | null;
  alerts: WorktreeAlert[];
}

export interface Project {
  name: string;
  directory: string;
  base: string | null;
  stashes: number;
  worktrees: Worktree[];
}

export type Checks = 'passed' | 'failed' | 'running';
export type Review = 'approved' | 'changesRequested' | 'required';
export type GithubFailure = 'noGh' | 'loggedOut' | 'noAccess' | 'offline' | 'failed';

export interface PullRequest {
  branch: string;
  number: number;
  draft: boolean;
  checks: Checks | null;
  review: Review | null;
  openThreads: number;
  conflicting: boolean | null;
}

export interface Repository {
  issues: number;
  pullRequests: number;
  release: string | null;
  checks: Checks | null;
  securityAlerts: number;
  branches: PullRequest[];
}

export interface GithubReport {
  checkedAt: number;
  accounts: {
    login: string;
    reviewRequests: number;
    assignedIssues: number;
    error: GithubFailure | null;
  }[];
  projects: { directory: string; repository: Repository | null; error: GithubFailure | null }[];
}

export interface Quota {
  kind: AgentKind;
  windows: { minutes: number; usedPercent: number; resetsAt: number }[];
  observedAt: number | null;
}
