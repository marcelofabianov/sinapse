<script lang="ts">
  import { animate } from './canvas';
  import { hardware, type HardwarePoint } from './store.svelte';
  import { GRID } from './theme';

  type Key = Exclude<keyof HardwarePoint, 'at'>;
  // `max` fixes the scale (percentages); without it the scale follows the peak.
  let { series, max }: { series: { key: Key; color: string }[]; max?: number } = $props();

  const WINDOW_MS = 60_000;
  // One sample of delay, so each new point slides in instead of popping.
  const DELAY_MS = 260;
  const MIN_PEAK = 100 * 1024;
  let shownPeak = MIN_PEAK;

  function peak(): number {
    let value = MIN_PEAK;
    for (const point of hardware) for (const { key } of series) value = Math.max(value, point[key]);
    return value;
  }

  function draw(context: CanvasRenderingContext2D, width: number, height: number, now: number) {
    const base = height - 1;
    context.fillStyle = GRID;
    context.fillRect(0, base, width, 1);
    if (hardware.length < 2) return;
    if (!max) shownPeak += (peak() - shownPeak) * 0.12;
    const top = max ?? shownPeak;
    const x = (at: number) => width - ((now - DELAY_MS - at) / WINDOW_MS) * width;
    const y = (value: number) => base - (Math.min(value, top) / top) * (base - 3);

    for (const { key, color } of series) {
      const line = new Path2D();
      hardware.forEach((point, index) => {
        if (index === 0) line.moveTo(x(point.at), y(point[key]));
        else line.lineTo(x(point.at), y(point[key]));
      });
      const area = new Path2D(line);
      area.lineTo(x(hardware[hardware.length - 1]!.at), base);
      area.lineTo(x(hardware[0]!.at), base);
      context.globalAlpha = 0.1;
      context.fillStyle = color;
      context.fill(area);
      context.globalAlpha = 1;
      context.strokeStyle = color;
      context.lineWidth = 2;
      context.lineJoin = 'round';
      context.stroke(line);
    }
  }
</script>

<div><canvas {@attach animate(draw)} aria-hidden="true"></canvas></div>

<style>
  div {
    position: relative;
    flex: 1;
    min-height: 48px;
  }
  canvas {
    position: absolute;
    inset: 0;
  }
</style>
