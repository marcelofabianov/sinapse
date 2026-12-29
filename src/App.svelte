<script lang="ts">
  import { onMount } from 'svelte';
  import Core from './lib/Core.svelte';
  import HardwareCard from './lib/HardwareCard.svelte';
  import McpPanel from './lib/McpPanel.svelte';
  import Sessions from './lib/Sessions.svelte';
  import Quotas from './lib/Quotas.svelte';
  import Section, { type Fact } from './lib/Section.svelte';
  import Sparkline from './lib/Sparkline.svelte';
  import Timeline from './lib/Timeline.svelte';
  import Toolbar from './lib/Toolbar.svelte';
  import Worktrees from './lib/Worktrees.svelte';
  import { bytes, celsius, percent, rate } from './lib/format';
  import { connect, live } from './lib/store.svelte';
  import { HARDWARE, HARDWARE_ALT, HEAT_LABEL, cpuHeat, gpuHeat } from './lib/theme';

  onMount(connect);
  const now = $derived(live.snapshot);

  const facts = $derived.by((): Fact[] => {
    if (!now) return [];
    const { cpu, gpu, memory, processes } = now;
    const agents = processes.agents.reduce((sum, agent) => sum + agent.cpu, 0);
    const heats = [cpuHeat(cpu.temperature), gpuHeat(gpu?.temperature ?? null)];
    const heat = heats.includes('critical') ? 'critical' : heats.includes('warning') ? 'warning' : null;
    return [
      { text: `IAs usam ${percent(agents)} da CPU` },
      { text: `CPU ${percent(cpu.usage)}, ${celsius(cpu.temperature)}` },
      ...(gpu ? [{ text: `GPU ${percent(gpu.usage)}` }] : []),
      { text: `RAM ${bytes(memory.used)}` },
      ...(heat ? [{ text: HEAT_LABEL[heat], alert: heat } as const] : []),
    ];
  });
</script>

<main>
  <header class="top">
    <h1>Sinapse</h1>
    <span class={['status', { off: live.stale || live.error }]}>
      <i></i>{live.error ? 'Sem coleta' : live.stale ? 'Sem dados novos' : 'Ao vivo'}
    </span>
    {#if now}
      <span class="own">
        O Sinapse usa {percent(now.processes.own.cpu)} da CPU e {bytes(now.processes.own.memory)}
      </span>
    {/if}
    <Toolbar />
  </header>

  {#if live.error}
    <p class="card">Não foi possível iniciar a coleta: {live.error}</p>
  {:else if now}
    <Quotas />
    <Section id="hardware" title="Hardware" {facts}>
      <div class="overview">
        <Core />
        <div class="hardware">
          <HardwareCard
            title="CPU"
            value={percent(now.cpu.usage)}
            detail="{celsius(now.cpu.temperature)} · {(now.cpu.frequencyMhz / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GHz"
            heat={cpuHeat(now.cpu.temperature)}
          >
            <div class="cores" role="img" aria-label="Uso de cada núcleo">
              {#each now.cpu.cores as core, index (index)}
                <span title="Núcleo lógico {index + 1}: {percent(core)}"><i style:transform="scaleY({core / 100})"></i></span>
              {/each}
            </div>
            <Sparkline series={[{ key: 'cpu', color: HARDWARE }]} max={100} />
          </HardwareCard>

          {#if now.gpu}
            <HardwareCard
              title="GPU"
              value={percent(now.gpu.usage)}
              detail="{celsius(now.gpu.temperature)} · {Math.round(now.gpu.watts ?? 0)} W · {now.gpu.fanRpm ?? 0} rpm"
              heat={gpuHeat(now.gpu.temperature)}
            >
              <Sparkline series={[{ key: 'gpu', color: HARDWARE }]} max={100} />
            </HardwareCard>
            <HardwareCard
              title="Memória da GPU"
              value={bytes(now.gpu.vramUsed)}
              detail="{percent((now.gpu.vramUsed / now.gpu.vramTotal) * 100)} de {bytes(now.gpu.vramTotal)}"
            >
              <Sparkline series={[{ key: 'vram', color: HARDWARE }]} max={100} />
            </HardwareCard>
          {/if}

          <HardwareCard
            title="Memória RAM"
            value={bytes(now.memory.used)}
            detail="{percent((now.memory.used / now.memory.total) * 100)} de {bytes(now.memory.total)} · swap {bytes(now.memory.swapUsed)}"
          >
            <Sparkline series={[{ key: 'memory', color: HARDWARE }]} max={100} />
          </HardwareCard>

          <HardwareCard
            title="Disco"
            value={rate(now.disk.readPerSecond + now.disk.writtenPerSecond)}
            detail="{celsius(now.disk.temperature)} · {bytes(now.disk.used)} de {bytes(now.disk.total)}"
          >
            <p class="legend">
              <i style:background={HARDWARE}></i>Leitura <i style:background={HARDWARE_ALT}></i>Escrita
            </p>
            <Sparkline series={[{ key: 'read', color: HARDWARE }, { key: 'written', color: HARDWARE_ALT }]} />
          </HardwareCard>

          <HardwareCard
            title="Rede"
            value={rate(now.network.receivedPerSecond + now.network.sentPerSecond)}
            detail="↓ {rate(now.network.receivedPerSecond)} · ↑ {rate(now.network.sentPerSecond)}"
          >
            <p class="legend">
              <i style:background={HARDWARE}></i>Download <i style:background={HARDWARE_ALT}></i>Upload
            </p>
            <Sparkline series={[{ key: 'received', color: HARDWARE }, { key: 'sent', color: HARDWARE_ALT }]} />
          </HardwareCard>
        </div>
      </div>
    </Section>
    <Timeline />
    <Sessions />
    <Worktrees />
    <McpPanel />
  {:else}
    <p class="status">Lendo os sensores…</p>
  {/if}
</main>

<style>
  main {
    display: grid;
    gap: 16px;
    padding: 20px 24px 24px;
    max-width: 1800px;
    margin: 0 auto;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
  }
  h1 {
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .status,
  .own,
  .legend {
    font-size: 12px;
    color: var(--ink-2);
  }
  .status,
  .legend {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .status i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--good);
  }
  .status.off i {
    background: var(--critical);
  }
  .legend i {
    width: 10px;
    height: 3px;
    border-radius: 2px;
  }
  .overview {
    display: grid;
    grid-template-columns: minmax(400px, 5fr) 7fr;
    gap: 16px;
  }
  .hardware {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }
  .cores {
    display: flex;
    gap: 2px;
    height: 24px;
    margin-bottom: 8px;
  }
  .cores span {
    flex: 1;
    background: var(--track);
    border-radius: 2px;
    overflow: hidden;
  }
  .cores i {
    display: block;
    height: 100%;
    background: #338ced;
    transform-origin: bottom;
  }
  @media (max-width: 1080px) {
    .overview {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
