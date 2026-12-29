import { Channel, invoke } from '@tauri-apps/api/core';
import { savePreferences } from './preferences.svelte';
import type { AgentKind, GithubReport, Project, Quota, Session, Snapshot } from './types';

const HARDWARE_WINDOW_MS = 65_000;
const TIMELINE_WINDOW_MS = 190_000;
const STALE_MS = 3_000;

export interface HardwarePoint {
  at: number;
  cpu: number;
  gpu: number;
  memory: number;
  vram: number;
  read: number;
  written: number;
  received: number;
  sent: number;
}

export interface TimelinePoint {
  at: number;
  total: number;
  agents: Record<AgentKind, number>;
}

// Read by the canvases on every frame, so they stay outside Svelte's reactivity.
export const hardware: HardwarePoint[] = [];
export const timeline: TimelinePoint[] = [];

class Live {
  snapshot = $state.raw<Snapshot | null>(null);
  sessions = $state.raw<Session[]>([]);
  projects = $state.raw<Project[]>([]);
  github = $state.raw<GithubReport>({ checkedAt: 0, accounts: [], projects: [] });
  quotas = $state.raw<Quota[]>([]);
  /** Wall clock, refreshed every second for the "há 5 min" labels. */
  clock = $state(Date.now());
  stale = $state(false);
  error = $state<string | null>(null);
}
export const live = new Live();

let cpuSinceLastPoint: number[] = [];
let lastArrival = 0;

function dropOlderThan(points: { at: number }[], limit: number) {
  while (points[0] && points[0].at < limit) points.shift();
}

function receive(snapshot: Snapshot) {
  const at = performance.now();
  lastArrival = at;
  live.stale = false;
  live.snapshot = snapshot;

  const { cpu, gpu, memory, disk, network } = snapshot;
  hardware.push({
    at,
    cpu: cpu.usage,
    gpu: gpu?.usage ?? 0,
    memory: (memory.used / memory.total) * 100,
    vram: gpu ? (gpu.vramUsed / gpu.vramTotal) * 100 : 0,
    read: disk.readPerSecond,
    written: disk.writtenPerSecond,
    received: network.receivedPerSecond,
    sent: network.sentPerSecond,
  });
  dropOlderThan(hardware, at - HARDWARE_WINDOW_MS);

  cpuSinceLastPoint.push(cpu.usage);
  if (snapshot.processesUpdated) addTimelinePoint(at, snapshot);
}

// Process usage covers one second, so the total is averaged over the same span.
function addTimelinePoint(at: number, snapshot: Snapshot) {
  const total = cpuSinceLastPoint.reduce((sum, value) => sum + value, 0) / cpuSinceLastPoint.length;
  cpuSinceLastPoint = [];
  const agents = Object.fromEntries(
    snapshot.processes.agents.map((agent) => [agent.kind, agent.cpu]),
  ) as Record<AgentKind, number>;
  timeline.push({ at, total, agents });
  dropOlderThan(timeline, at - TIMELINE_WINDOW_MS);
}

export function connect(): () => void {
  const channel = new Channel<Snapshot>();
  channel.onmessage = receive;
  const sessions = new Channel<Session[]>();
  sessions.onmessage = (open) => {
    live.sessions = open;
  };
  const projects = new Channel<Project[]>();
  projects.onmessage = (open) => {
    live.projects = open;
  };
  const github = new Channel<GithubReport>();
  github.onmessage = (report) => {
    live.github = report;
  };
  const quotas = new Channel<Quota[]>();
  quotas.onmessage = (limits) => {
    live.quotas = limits;
  };
  invoke('stream_metrics', { channel, sessions, projects, github, quotas }).catch((cause: unknown) => {
    live.error = String(cause);
  });
  savePreferences().catch((cause: unknown) => {
    live.error = String(cause);
  });
  const watchdog = setInterval(() => {
    live.clock = Date.now();
    live.stale = lastArrival > 0 && performance.now() - lastArrival > STALE_MS;
  }, 1_000);
  return () => clearInterval(watchdog);
}
