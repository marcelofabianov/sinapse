<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Section, { type Fact } from './Section.svelte';
  import { duration, percent } from './format';
  import { live } from './store.svelte';
  import { AGENTS } from './theme';
  import type { Quota } from './types';

  const EMPTY: Partial<Record<Quota['kind'], string>> = {
    claude: 'Sem dados ainda. O README mostra como receber os limites do Claude.',
    codex: 'Sem dados ainda. Clique em Atualizar.',
  };

  let busy = $state(false);
  let error = $state<string | null>(null);

  async function refresh() {
    busy = true;
    error = null;
    try {
      await invoke('refresh_quotas');
    } catch (cause) {
      error = String(cause);
    } finally {
      busy = false;
    }
  }

  const windowName = (minutes: number) =>
    minutes === 10_080 ? 'Semana' : `${Math.round(minutes / 60)} horas`;

  const level = (used: number) => (used >= 95 ? 'critical' : used >= 80 ? 'warning' : null);

  function reset(at: number): string {
    if (at <= live.clock) return 'já reiniciou';
    const date = new Date(at);
    const time = date.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    const midnight = (value: number) => new Date(value).setHours(0, 0, 0, 0);
    const days = Math.round((midnight(at) - midnight(live.clock)) / 86_400_000);
    const day =
      days === 0
        ? 'hoje'
        : days === 1
          ? 'amanhã'
          : date.toLocaleDateString('pt-BR', { weekday: 'short', day: '2-digit', month: '2-digit' });
    return `reinicia ${day} às ${time}`;
  }

  const facts = $derived(
    live.quotas.flatMap((quota) =>
      quota.windows
        .filter((limit) => limit.resetsAt > live.clock)
        .map((limit): Fact => {
          const used = percent(Math.round(limit.usedPercent));
          const name = `${AGENTS[quota.kind].name}, ${windowName(limit.minutes).toLowerCase()}`;
          return { text: `${name}: ${used}`, alert: level(limit.usedPercent) ?? undefined };
        }),
    ),
  );

  const age = (at: number) => duration(Math.max(0, Math.round((live.clock - at) / 1000)));
</script>

{#if live.quotas.length > 0}
  <Section id="quotas" title="Limites das IAs" {facts}>
    <div class="card">
      <div class="tools">
        {#each live.quotas as quota (quota.kind)}
          <article>
            <h3>
              <i style:background={AGENTS[quota.kind].color}></i>{AGENTS[quota.kind].name}
              {#if quota.observedAt}<small>dado de {age(quota.observedAt)} atrás</small>{/if}
            </h3>
            {#each quota.windows as limit (limit.minutes)}
              {const over = $derived(limit.resetsAt <= live.clock)}
              {const alert = $derived(over ? null : level(limit.usedPercent))}
              <div class="limit">
                <span>{windowName(limit.minutes)}</span>
                <div
                  class="meter"
                  role="meter"
                  aria-label="{AGENTS[quota.kind].name}, {windowName(limit.minutes)}"
                  aria-valuemin="0"
                  aria-valuemax="100"
                  aria-valuenow={over ? 0 : Math.round(limit.usedPercent)}
                >
                  <b class={alert} style:width="{over ? 0 : Math.min(limit.usedPercent, 100)}%"></b>
                </div>
                <strong>
                  {#if alert}<em class={alert}>▲</em>{/if}
                  {over ? '—' : percent(Math.round(limit.usedPercent))}
                </strong>
                <small>{reset(limit.resetsAt)}</small>
              </div>
            {:else}
              <p>{EMPTY[quota.kind]}</p>
            {/each}
          </article>
        {/each}
      </div>
      <footer>
        {#if error}<p role="alert"><em class="warning">▲</em> {error}</p>{/if}
        <button type="button" disabled={busy} onclick={refresh} aria-label="Atualizar os limites">
          {busy ? 'Atualizando…' : 'Atualizar'}
        </button>
      </footer>
    </div>
  </Section>
{/if}

<style>
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
    margin-top: 10px;
  }
  footer button {
    margin-left: auto;
  }
  .tools {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr));
    gap: 16px 40px;
  }
  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
    font-size: 14px;
    font-weight: 600;
  }
  i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
  h3 small {
    font-weight: 400;
  }
  small,
  p,
  .limit > span {
    font-size: 12px;
    color: var(--ink-2);
  }
  .limit {
    display: grid;
    grid-template-columns: 56px minmax(60px, 1fr) 62px 176px;
    align-items: center;
    gap: 12px;
    min-height: 28px;
    font-variant-numeric: tabular-nums;
  }
  .meter {
    height: 8px;
    overflow: hidden;
    background: var(--track);
    border-radius: 4px;
  }
  .meter b {
    display: block;
    height: 100%;
    background: #338ced;
    border-radius: 4px;
  }
  .meter .warning {
    background: var(--warning);
  }
  .meter .critical {
    background: var(--critical);
  }
  strong {
    font-size: 15px;
    font-weight: 600;
    text-align: right;
  }
  em {
    font-size: 12px;
    font-style: normal;
  }
  em.warning {
    color: var(--warning);
  }
  em.critical {
    color: var(--critical);
  }
</style>
