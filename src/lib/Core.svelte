<script lang="ts">
  import { animate } from './canvas';
  import { percent } from './format';
  import { live } from './store.svelte';
  import {
    AGENTS, AGENT_KINDS, FONT, GRID, HEAT_COLOR, HEAT_LABEL, INK, INK_2, SURFACE, cpuHeat, gpuHeat,
  } from './theme';
  import type { AgentKind } from './types';

  const TURN = Math.PI * 2;
  const MAX_PULSES = 6;
  const still = window.matchMedia('(prefers-reduced-motion: reduce)');

  const agentsCpu = $derived(
    live.snapshot?.processes.agents.reduce((sum, agent) => sum + agent.cpu, 0) ?? 0,
  );
  const heat = $derived.by(() => {
    const cpu = cpuHeat(live.snapshot?.cpu.temperature ?? null);
    const gpu = gpuHeat(live.snapshot?.gpu?.temperature ?? null);
    if (cpu === 'critical' || gpu === 'critical') return 'critical';
    return cpu === 'warning' || gpu === 'warning' ? 'warning' : 'normal';
  });

  // Eased values, so the ring glides between readings.
  const shown = Object.fromEntries(AGENT_KINDS.map((kind) => [kind, 0])) as Record<AgentKind, number>;
  const travel = { ...shown };
  let shownTotal = 0;
  let breath = 0;
  let before = 0;

  function draw(context: CanvasRenderingContext2D, width: number, height: number, now: number) {
    const snapshot = live.snapshot;
    if (!snapshot) return;
    const seconds = Math.min((now - before) / 1000, 0.1);
    before = now;
    const ease = 1 - Math.exp(-seconds * 5);
    shownTotal += (snapshot.cpu.usage - shownTotal) * ease;
    if (!still.matches) breath += seconds * (0.8 + shownTotal / 25);

    const size = Math.min(width, height);
    const center = { x: width / 2, y: height / 2 };
    const orbit = size * 0.385;
    const ring = size * 0.225;
    drawGlow(context, center, ring);

    snapshot.processes.agents.forEach((agent, index) => {
      shown[agent.kind] += (agent.cpu - shown[agent.kind]) * ease;
      const angle = -Math.PI / 2 + (index * TURN) / AGENT_KINDS.length;
      const node = {
        x: center.x + Math.cos(angle) * orbit,
        y: center.y + Math.sin(angle) * orbit,
      };
      const edge = {
        x: center.x + Math.cos(angle) * (ring + 10),
        y: center.y + Math.sin(angle) * (ring + 10),
      };
      if (!still.matches) travel[agent.kind] += seconds * (0.25 + Math.min(shown[agent.kind], 50) / 40);
      drawSynapse(context, agent.kind, agent.processes > 0, node, edge, angle);
    });
    drawRing(context, center, ring);
  }

  type Point = { x: number; y: number };

  function drawGlow(context: CanvasRenderingContext2D, center: Point, ring: number) {
    const radius = ring * (1.45 + Math.sin(breath) * 0.08);
    const glow = context.createRadialGradient(center.x, center.y, ring * 0.3, center.x, center.y, radius);
    glow.addColorStop(0, `${HEAT_COLOR[heat]}55`);
    glow.addColorStop(1, `${HEAT_COLOR[heat]}00`);
    context.fillStyle = glow;
    context.beginPath();
    context.arc(center.x, center.y, radius, 0, TURN);
    context.fill();
    context.fillStyle = SURFACE;
    context.beginPath();
    context.arc(center.x, center.y, ring - 9, 0, TURN);
    context.fill();
  }

  function drawSynapse(
    context: CanvasRenderingContext2D, kind: AgentKind, active: boolean,
    node: Point, edge: Point, angle: number,
  ) {
    const { name, color } = AGENTS[kind];
    const bend = {
      x: (node.x + edge.x) / 2 - Math.sin(angle) * 22,
      y: (node.y + edge.y) / 2 + Math.cos(angle) * 22,
    };
    context.strokeStyle = active ? color : GRID;
    context.globalAlpha = active ? 0.55 : 1;
    context.lineWidth = 2;
    context.beginPath();
    context.moveTo(node.x, node.y);
    context.quadraticCurveTo(bend.x, bend.y, edge.x, edge.y);
    context.stroke();
    context.globalAlpha = 1;

    if (active) {
      const pulses = Math.min(1 + Math.ceil(shown[kind] / 5), MAX_PULSES);
      context.fillStyle = color;
      for (let index = 0; index < pulses; index += 1) {
        const step = (travel[kind] + index / pulses) % 1;
        const rest = 1 - step;
        const x = rest * rest * node.x + 2 * rest * step * bend.x + step * step * edge.x;
        const y = rest * rest * node.y + 2 * rest * step * bend.y + step * step * edge.y;
        context.beginPath();
        context.arc(x, y, 3.5, 0, TURN);
        context.fill();
      }
      context.globalAlpha = 0.18;
      context.beginPath();
      context.arc(node.x, node.y, 14 + Math.min(shown[kind], 40) * 0.35, 0, TURN);
      context.fill();
      context.globalAlpha = 1;
    }
    context.fillStyle = active ? color : GRID;
    context.beginPath();
    context.arc(node.x, node.y, active ? 9 : 6, 0, TURN);
    context.fill();

    context.textAlign = 'center';
    context.fillStyle = active ? INK : INK_2;
    context.font = `500 13px ${FONT}`;
    const above = node.y < edge.y - 40;
    context.fillText(name, node.x, node.y + (above ? -36 : 34));
    context.fillStyle = INK_2;
    context.font = `12px ${FONT}`;
    context.fillText(active ? percent(shown[kind]) : 'inativo', node.x, node.y + (above ? -20 : 50));
  }

  // The full circle is the whole CPU: one segment per AI, then everything else.
  function drawRing(context: CanvasRenderingContext2D, center: Point, radius: number) {
    const gap = 2 / radius;
    let start = -Math.PI / 2;
    const segment = (share: number, color: string) => {
      const sweep = (Math.min(share, 100) / 100) * TURN;
      if (sweep > gap) {
        context.strokeStyle = color;
        context.beginPath();
        context.arc(center.x, center.y, radius, start, start + sweep - gap);
        context.stroke();
      }
      start += sweep;
    };
    context.lineWidth = 12;
    context.strokeStyle = GRID;
    context.beginPath();
    context.arc(center.x, center.y, radius, 0, TURN);
    context.stroke();
    let agents = 0;
    for (const kind of AGENT_KINDS) {
      segment(shown[kind], AGENTS[kind].color);
      agents += shown[kind];
    }
    segment(Math.max(shownTotal - agents, 0), '#7b8294');
  }
</script>

<section class="card">
  <canvas {@attach animate(draw)} aria-hidden="true"></canvas>
  <div class="hero">
    <span>IAs usam</span>
    <strong>{percent(agentsCpu)}</strong>
    <span>da CPU agora</span>
  </div>
  <p>
    <i style:color={HEAT_COLOR[heat]}>{heat === 'normal' ? '●' : '▲'}</i>
    {HEAT_LABEL[heat]}
    <span><i class="other">●</i> Outros programas</span>
  </p>
</section>

<style>
  section {
    position: relative;
    min-height: 400px;
    padding: 0;
    background: none;
    border: none;
  }
  canvas {
    position: absolute;
    inset: 0;
  }
  .hero {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    color: var(--ink-2);
    font-size: 13px;
    pointer-events: none;
  }
  strong {
    font-size: 48px;
    font-weight: 600;
    line-height: 1.1;
    letter-spacing: -0.03em;
    color: var(--ink);
  }
  p {
    position: absolute;
    left: 4px;
    top: 0;
    display: grid;
    gap: 4px;
    font-size: 12px;
    color: var(--ink-2);
    grid-template-columns: auto 1fr;
    column-gap: 6px;
  }
  p span {
    display: contents;
  }
  i {
    font-style: normal;
  }
  .other {
    color: #7b8294;
  }
</style>
