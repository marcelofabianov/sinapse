// One shared loop for every canvas. The webview stops it while the window is hidden.
const FRAME_MS = 1000 / 30;

type Draw = (context: CanvasRenderingContext2D, width: number, height: number, now: number) => void;

const frames = new Set<(now: number) => void>();
let handle = 0;
let last = 0;

function tick(now: number) {
  handle = requestAnimationFrame(tick);
  if (now - last < FRAME_MS - 2) return;
  last = now;
  for (const frame of frames) frame(now);
}

export const animate = (draw: Draw) => (canvas: HTMLCanvasElement) => {
  const context = canvas.getContext('2d');
  if (!context) return;
  let width = 0;
  let height = 0;
  const observer = new ResizeObserver(([entry]) => {
    if (!entry) return;
    const ratio = window.devicePixelRatio || 1;
    width = entry.contentRect.width;
    height = entry.contentRect.height;
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
  });
  observer.observe(canvas);

  const frame = (now: number) => {
    if (width === 0 || height === 0) return;
    context.clearRect(0, 0, width, height);
    draw(context, width, height, now);
  };
  frames.add(frame);
  if (frames.size === 1) handle = requestAnimationFrame(tick);

  return () => {
    observer.disconnect();
    frames.delete(frame);
    if (frames.size === 0) cancelAnimationFrame(handle);
  };
};
