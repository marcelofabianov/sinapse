<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { GITHUB_FAILURES, folderName } from './labels';
  import { preferences, savePreferences } from './preferences.svelte';
  import { addFolder, type Space } from './spaces';
  import type { GithubFailure } from './types';

  let { dialog = $bindable() }: { dialog?: HTMLDialogElement } = $props();
  let error = $state<string | null>(null);
  /** Space whose account is being chosen. */
  let choosing = $state<string | null>(null);
  let accounts = $state.raw<string[] | null>(null);

  const short = (folder: string) => folder.replace(/^\/home\/[^/]+(?=\/|$)/, '~');

  async function pickFolder(): Promise<string | null> {
    error = null;
    try {
      return await open({ directory: true, title: 'Escolher uma pasta' });
    } catch (cause) {
      error = `Não foi possível abrir o seletor de pastas: ${cause}`;
      return null;
    }
  }

  async function create() {
    const folder = await pickFolder();
    if (!folder) return;
    const folders = addFolder([], folder);
    preferences.spaces.push({ id: crypto.randomUUID(), name: folderName(folders[0]!), folders });
    void savePreferences();
  }

  async function grow(space: Space) {
    const folder = await pickFolder();
    if (!folder) return;
    space.folders = addFolder(space.folders, folder);
    void savePreferences();
  }

  function shrink(space: Space, folder: string) {
    space.folders = space.folders.filter((other) => other !== folder);
    void savePreferences();
  }

  function rename(space: Space, input: HTMLInputElement) {
    space.name = input.value.trim() || folderName(space.folders[0]!);
    input.value = space.name;
    void savePreferences();
  }

  // Listing the accounts already uses the network, so it waits for the click.
  async function chooseAccount(space: Space) {
    error = null;
    choosing = space.id;
    accounts = null;
    try {
      accounts = await invoke<string[]>('github_accounts');
      if (accounts.length === 0) error = 'O gh não tem nenhuma conta. Entre com gh auth login.';
    } catch (failure) {
      error = GITHUB_FAILURES[failure as GithubFailure] ?? String(failure);
    }
    if (error) choosing = null;
  }

  function setAccount(space: Space, account: string | null) {
    space.account = account;
    choosing = null;
    void savePreferences();
  }

  function remove(space: Space) {
    preferences.spaces = preferences.spaces.filter((other) => other.id !== space.id);
    if (preferences.space === space.id) preferences.space = null;
    void savePreferences();
  }
</script>

<dialog bind:this={dialog} aria-labelledby="spaces-title">
  <h3 id="spaces-title">Espaços</h3>
  <p>Cada espaço mostra só as sessões, as worktrees e os servidores MCP das pastas dele. O hardware continua sendo o da máquina inteira.</p>
  <ul>
    {#each preferences.spaces as space (space.id)}
      <li>
        <div class="row">
          <input
            type="text"
            value={space.name}
            maxlength="30"
            aria-label="Nome do espaço"
            onchange={(event) => rename(space, event.currentTarget)}
          />
          <button type="button" onclick={() => grow(space)}>Adicionar pasta</button>
          <button type="button" onclick={() => remove(space)} aria-label="Excluir o espaço {space.name}">
            Excluir
          </button>
        </div>
        {#each space.folders as folder (folder)}
          <div class="folder">
            <code title={folder}>{short(folder)}</code>
            {#if space.folders.length > 1}
              <button type="button" onclick={() => shrink(space, folder)} aria-label="Tirar {short(folder)}">
                Tirar
              </button>
            {/if}
          </div>
        {/each}
        <div class="folder">
          {#if choosing === space.id}
            {#if accounts}
              <select
                aria-label="Conta do GitHub"
                onchange={(event) => setAccount(space, event.currentTarget.value)}
              >
                <option value="" disabled selected>Escolha a conta</option>
                {#each accounts as account (account)}<option>{account}</option>{/each}
              </select>
            {:else}
              <span>Buscando as contas do gh…</span>
            {/if}
            <button type="button" onclick={() => (choosing = null)}>Cancelar</button>
          {:else if space.account}
            <span>GitHub: {space.account}</span>
            <button type="button" onclick={() => setAccount(space, null)}>Desligar</button>
          {:else}
            <span>GitHub desligado</span>
            <button type="button" onclick={() => chooseAccount(space)}>Ligar ao GitHub…</button>
          {/if}
        </div>
      </li>
    {:else}
      <li>Nenhum espaço ainda. Escolha uma pasta, como a dos seus projetos de trabalho.</li>
    {/each}
  </ul>
  <p>Com o GitHub ligado, o Sinapse consulta os projetos abertos do espaço a cada 2 minutos, pelo gh. Ele não guarda o token nem altera nada no GitHub.</p>
  {#if error}<p role="alert">▲ {error}</p>{/if}
  <footer>
    <button type="button" onclick={create}>Novo espaço…</button>
    <button type="button" onclick={() => dialog?.close()}>Fechar</button>
  </footer>
</dialog>

<style>
  dialog > p:not(:first-of-type) {
    margin: 0 0 14px;
    font-size: 12px;
    color: var(--ink-2);
  }
  ul {
    margin: 14px 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: 12px 0;
    font-size: 13px;
    border-top: 1px solid var(--hairline);
  }
  .row,
  .folder {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .folder {
    justify-content: space-between;
    min-height: 30px;
    margin-top: 4px;
  }
  input {
    flex: 1;
    min-width: 0;
    padding: 6px 10px;
    font: inherit;
    color: var(--ink);
    background: var(--page);
    border: 1px solid var(--hairline);
    border-radius: 8px;
    user-select: text;
  }
  code {
    font-size: 12px;
    color: var(--ink-2);
    overflow-wrap: anywhere;
  }
</style>
