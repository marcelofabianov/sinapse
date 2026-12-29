<script lang="ts">
  import Section from './Section.svelte';
  import { animate } from './canvas';
  import { percent } from './format';
  import { timeline, type TimelinePoint } from './store.svelte';
  import { AGENTS, AGENT_KINDS, FONT, GRID, INK, INK_2, SURFACE } from './theme';

  const WINDOW_MS = 180_000;
  const DELAY_MS = 1_050;
  const LEFT = 44;
  const BOTTOM = 22;
  const TOP = 8;
  const TICKS = [0, 25, 50, 75, 100];

  let pointer = $state<number | null>(null);
  let boxWidth = $state(0);
  let hovered = $state.raw<{ point: TimelinePoint; x: number; ago: number } | null>(null);

  function draw(context: CanvasRenderingContext2D, width: number, height: number, now: number) {
    const base = height - BOTTOM;
    const plot = width - LEFT;
    const x = (at: number) => width - ((now - DELAY_MS - at) / WINDOW_MS) * plot;
    const y = (value: number) => base - (Math.min(value, 100) / 100) * (base - TOP);
    drawAxes(context, width, base, plot, y);
    if (timeline.length > 1) {
      context.save();
      context.beginPath();
      context.rect(LEFT, 0, plot, height);
      context.clip();
      drawAgents(context, x, y);
      drawTotal(context, x, y);
      context.restore();
    }
    drawCrosshair(context, x, y, base, now);
  }

  function drawAxes(
    context: CanvasRenderingContext2D, width: number, base: number, plot: number,
    y: (value: number) => number,
  ) {
    context.font = `11px ${FONT}`;
    context.textAlign = 'right';
    for (const tick of TICKS) {
      context.fillStyle = GRID;
      context.fillRect(LEFT, Math.round(y(tick)), plot, 1);
      context.fillStyle = INK_2;
      context.fillText(`${tick}%`, LEFT - 8, y(tick) + 4);
    }
    context.fillText('agora', width, base + 17);
    context.textAlign = 'center';
    for (const minutes of [1, 2]) {
      context.fillText(`há ${minutes} min`, width - ((minutes * 60_000) / WINDOW_MS) * plot, base + 17);
    }
  }

  type Scale = (value: number) => number;

  function drawAgents(context: CanvasRenderingContext2D, x: Scale, y: Scale) {
    const floor = timeline.map(() => 0);
    for (const kind of AGENT_KINDS) {
      if (!timeline.some((point) => point.agents[kind] > 0)) continue;
      const area = new Path2D();
      const edge = new Path2D();
      timeline.forEach((point, index) => {
        const top = y(floor[index]! + point.agents[kind]);
        if (index === 0) edge.moveTo(x(point.at), top);
        else edge.lineTo(x(point.at), top);
      });
      area.addPath(edge);
      for (let index = timeline.length - 1; index >= 0; index -= 1) {
        area.lineTo(x(timeline[index]!.at), y(floor[index]!));
      }
      context.fillStyle = AGENTS[kind].color;
      context.globalAlpha = 0.75;
      context.fill(area);
      context.globalAlpha = 1;
      // Surface-colored edge: the 2px gap that separates stacked layers.
      context.strokeStyle = SURFACE;
      context.lineWidth = 2;
      context.stroke(edge);
      timeline.forEach((point, index) => (floor[index]! += point.agents[kind]));
    }
  }

  function drawTotal(context: CanvasRenderingContext2D, x: Scale, y: Scale) {
    context.beginPath();
    for (const point of timeline) context.lineTo(x(point.at), y(point.total));
    context.strokeStyle = INK;
    context.lineWidth = 2;
    context.lineJoin = 'round';
    context.stroke();
  }

  function drawCrosshair(
    context: CanvasRenderingContext2D, x: Scale, y: Scale, base: number, now: number,
  ) {
    if (pointer === null || pointer < LEFT || timeline.length === 0) {
      hovered = null;
      return;
    }
    const target = pointer;
    const point = timeline.reduce((best, candidate) =>
      Math.abs(x(candidate.at) - target) < Math.abs(x(best.at) - target) ? candidate : best,
    );
    const at = x(point.at);
    context.fillStyle = INK_2;
    context.fillRect(Math.round(at), TOP, 1, base - TOP);
    context.beginPath();
    context.arc(at, y(point.total), 5, 0, Math.PI * 2);
    context.fillStyle = INK;
    context.fill();
    context.strokeStyle = SURFACE;
    context.lineWidth = 2;
    context.stroke();
    hovered = { point, x: at, ago: Math.max(0, Math.round((now - DELAY_MS - point.at) / 1000)) };
  }
</script>

<Section
  id="timeline"
  title="Quem está usando a CPU"
  facts={[{ text: 'Últimos 3 minutos' }, { text: 'Máquina inteira' }]}
>
  <section class="card">
    <ul>
      <li><i class="line"></i>CPU total</li>
        {#each AGENT_KINDS as kind (kind)}
          <li><i style:background={AGENTS[kind].color}></i>{AGENTS[kind].name}</li>
        {/each}
    </ul>
    <div
      class="plot"
      role="img"
      aria-label="Uso da CPU nos últimos 3 minutos, por IA"
      bind:clientWidth={boxWidth}
      onpointermove={(event) => (pointer = event.offsetX)}
      onpointerleave={() => (pointer = null)}
    >
      <canvas {@attach animate(draw)}></canvas>
      {#if hovered}
        <div class={['tip', { flip: hovered.x > boxWidth - 190 }]} style:left="{hovered.x}px">
          <span>há {hovered.ago} s</span>
          <b><i class="line"></i>CPU total <em>{percent(hovered.point.total)}</em></b>
          {#each AGENT_KINDS.filter((kind) => hovered!.point.agents[kind] > 0) as kind (kind)}
            <b>
              <i style:background={AGENTS[kind].color}></i>{AGENTS[kind].name}
              <em>{percent(hovered.point.agents[kind])}</em>
            </b>
          {/each}
        </div>
      {/if}
    </div>
  </section>
</Section>

<style>
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-bottom: 12px;
    padding: 0;
    list-style: none;
    font-size: 12px;
    color: var(--ink-2);
  }
  li,
  b {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  i {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    flex: none;
  }
  .line {
    height: 2px;
    background: var(--ink);
  }
  .plot {
    position: relative;
    height: 170px;
  }
  .tip {
    position: absolute;
    top: 8px;
    margin-left: 12px;
    width: 170px;
    padding: 10px 12px;
    display: grid;
    gap: 4px;
    font-size: 12px;
    background: #1b2030;
    border: 1px solid var(--hairline);
    border-radius: 10px;
    pointer-events: none;
  }
  .tip.flip {
    margin-left: -182px;
  }
  .tip span {
    color: var(--ink-2);
  }
  .tip b {
    font-weight: 400;
  }
  em {
    margin-left: auto;
    font-style: normal;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
