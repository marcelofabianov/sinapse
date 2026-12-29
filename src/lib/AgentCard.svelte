<script lang="ts">
  import { bytes, duration, percent } from './format';
  import { AGENTS } from './theme';
  import type { AgentUsage } from './types';

  let { agent }: { agent: AgentUsage } = $props();
</script>

<section class="card">
  <h2><i style:background={AGENTS[agent.kind].color}></i>{AGENTS[agent.kind].name}</h2>
    <dl>
      <dt>CPU</dt><dd>{percent(agent.cpu)}</dd>
      <dt>Memória</dt><dd>{bytes(agent.memory)}</dd>
      <dt>Sessões</dt><dd>{agent.sessions}</dd>
      <dt>Processos</dt><dd>{agent.processes}</dd>
      <dt>Aberto há</dt><dd>{duration(agent.longestSeconds)}</dd>
    </dl>
</section>

<style>
  h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 10px;
  }
  i {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
  dt {
    color: var(--ink-2);
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px 8px;
    font-size: 13px;
  }
  dd {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
