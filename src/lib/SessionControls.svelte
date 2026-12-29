<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { bytes, plural } from './format';
  import { folderName } from './labels';
  import { AGENTS } from './theme';
  import type { Limits, Session } from './types';

  let { session, discreet }: { session: Session; discreet: boolean } = $props();

  const GIB = 1024 ** 3;
  const CPU_OPTIONS = [25, 50, 75];
  const MEMORY_OPTIONS = [2, 4, 8, 16].map((size) => size * GIB);
  const CLOSE_TIMEOUT_MS = 10_000;

  let dialog = $state<HTMLDialogElement>();
  let busy = $state(false);
  let closing = $state(false);
  let error = $state<string | null>(null);

  const name = $derived(AGENTS[session.kind].name);
  const warnings = $derived(
    [
      session.state === 'working' ? 'Ela está trabalhando agora, e a tarefa será interrompida.' : '',
      session.subagentsActive > 0
        ? `${plural(session.subagentsActive, 'subagente ativo também será interrompido', 'subagentes ativos também serão interrompidos')}.`
        : '',
      session.kind === 'codex'
        ? 'O Codex não restaura o terminal ao sair assim. Se a digitação ficar estranha, digite reset nesse terminal.'
        : '',
    ].filter(Boolean),
  );

  async function run(command: string, extra: Record<string, unknown> = {}): Promise<boolean> {
    busy = true;
    error = null;
    try {
      await invoke(command, { sessionId: session.id, ...extra });
      return true;
    } catch (cause) {
      error = String(cause);
      return false;
    } finally {
      busy = false;
    }
  }

  const limit = (change: Partial<Limits>) =>
    run('limit_session', { limits: { ...session.limits, ...change } });

  const chosen = (event: Event) => Number((event.currentTarget as HTMLSelectElement).value) || null;

  async function close() {
    dialog?.close();
    if (!(await run('close_session'))) return;
    closing = true;
    // The card disappears when the session ends; still being here means it did not.
    setTimeout(() => {
      closing = false;
      error = 'A sessão ainda não fechou. Confira o terminal dela.';
    }, CLOSE_TIMEOUT_MS);
  }
</script>

<div class="actions">
  <button
    type="button"
    aria-pressed={session.limits.economy}
    disabled={busy || closing}
    title="A sessão cede a CPU quando outro programa precisa"
    onclick={() => limit({ economy: !session.limits.economy })}
  >
    {session.limits.economy ? '✓ Modo econômico' : 'Modo econômico'}
  </button>
  <button type="button" class="close" disabled={busy || closing} onclick={() => dialog?.showModal()}>
    {closing ? 'Encerrando…' : 'Encerrar'}
  </button>
</div>

<details>
  <summary>
    Limites{session.limits.cpuPercent ? ` · CPU ${session.limits.cpuPercent}%` : ''}{session.limits
      .memoryBytes
      ? ` · ${bytes(session.limits.memoryBytes)}`
      : ''}
  </summary>
  <label>
    CPU máxima
    <select
      disabled={busy || closing}
      value={session.limits.cpuPercent ?? 0}
      onchange={(event) => limit({ cpuPercent: chosen(event) })}
    >
      <option value={0}>Sem limite</option>
      {#each CPU_OPTIONS as option (option)}
        <option value={option}>{option}% da máquina</option>
      {/each}
    </select>
  </label>
  <label>
    Memória
    <select
      disabled={busy || closing}
      value={session.limits.memoryBytes ?? 0}
      onchange={(event) => limit({ memoryBytes: chosen(event) })}
    >
      <option value={0}>Sem limite</option>
      {#each MEMORY_OPTIONS as option (option)}
        <option value={option}>{bytes(option)}</option>
      {/each}
    </select>
  </label>
  <p>
    A memória conta a partir de quando o limite é ligado. Acima dele, a sessão fica lenta, mas não é
    encerrada.
  </p>
</details>
{#if error}<p class="error" role="alert">▲ {error}</p>{/if}

<dialog bind:this={dialog} aria-label="Encerrar sessão">
  <h4>Encerrar a sessão do {name}{discreet ? '' : ` em ${folderName(session.directory)}`}?</h4>
  {#each warnings as warning (warning)}<p>▲ {warning}</p>{/each}
  <p>A conversa continua salva, e você pode retomá-la depois pelo próprio {name}.</p>
  <div class="actions">
    <button type="button" onclick={() => dialog?.close()}>Cancelar</button>
    <button type="button" class="danger" onclick={close}>Encerrar sessão</button>
  </div>
</dialog>

<style>
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
  .close {
    margin-left: auto;
  }
  button[aria-pressed='true'] {
    background: #1b64be;
  }
  .danger {
    margin-left: auto;
    background: #b92c2d;
  }
  .danger:hover {
    background: #dc3c3d;
  }
  details {
    margin-top: 8px;
  }
  summary,
  details p {
    font-size: 12px;
    color: var(--ink-2);
  }
  details p {
    margin-top: 6px;
    line-height: 1.4;
  }
  label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 8px;
    font-size: 13px;
  }
  .error {
    margin-top: 8px;
    font-size: 12px;
  }
  dialog {
    margin: auto;
    width: min(420px, 90vw);
    padding: 20px;
    color: var(--ink);
    background: #1b2030;
    border: 1px solid var(--hairline);
    border-radius: 16px;
  }
  dialog::backdrop {
    background: rgba(0, 0, 0, 0.6);
  }
  h4 {
    font-size: 16px;
    font-weight: 600;
  }
  dialog p {
    margin-top: 10px;
    font-size: 13px;
    line-height: 1.5;
  }
</style>
