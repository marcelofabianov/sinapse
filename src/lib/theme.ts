import type { AgentKind } from './types';

// Categorical order validated for color blindness on --surface. Do not reorder.
export const AGENTS: Record<AgentKind, { name: string; color: string }> = {
  gemini: { name: 'Gemini', color: '#338ced' },
  claude: { name: 'Claude', color: '#e76624' },
  codex: { name: 'Codex', color: '#00a888' },
  ollama: { name: 'Ollama', color: '#d28e05' },
  opencode: { name: 'OpenCode', color: '#e24d8b' },
};
export const AGENT_KINDS = Object.keys(AGENTS) as AgentKind[];

export const HARDWARE = '#338ced';
export const HARDWARE_ALT = '#e76624';
export const INK = '#efefef';
export const INK_2 = '#9ca3b4';
export const GRID = '#232836';
export const SURFACE = '#10131c';
export const FONT = 'system-ui, "Adwaita Sans", sans-serif';

export type Heat = 'normal' | 'warning' | 'critical';
export const HEAT_COLOR: Record<Heat, string> = {
  normal: '#338ced',
  warning: '#fbb315',
  critical: '#dc3c3d',
};
export const HEAT_LABEL: Record<Heat, string> = {
  normal: 'Temperatura normal',
  warning: 'Quente',
  critical: 'Muito quente',
};

export function heat(celsius: number | null, warning: number, critical: number): Heat {
  if (celsius === null || celsius < warning) return 'normal';
  return celsius < critical ? 'warning' : 'critical';
}

// Ryzen 5000 throttles at 95 °C; amdgpu reports the edge sensor.
export const cpuHeat = (celsius: number | null) => heat(celsius, 82, 90);
export const gpuHeat = (celsius: number | null) => heat(celsius, 80, 90);
