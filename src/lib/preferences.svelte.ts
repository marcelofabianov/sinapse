import { invoke } from '@tauri-apps/api/core';
import type { Space } from './spaces';

const KEY = 'sinapse.preferences';
const DEFAULTS = {
  waiting: true,
  finished: true,
  heat: true,
  sharedFolder: true,
  discreet: false,
  spaces: [] as Space[],
  /** Id of the space on screen. `null` shows everything. */
  space: null as string | null,
  open: { hardware: true, sessions: true, worktrees: false, timeline: false, mcp: false },
};

export type SectionId = keyof typeof DEFAULTS.open;

function load(): typeof DEFAULTS {
  const defaults = structuredClone(DEFAULTS);
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    return { ...defaults, ...saved, open: { ...defaults.open, ...saved.open } };
  } catch {
    return defaults;
  }
}

export const preferences = $state(load());

/** Notifications are sent by the backend, which needs to know the choices. */
export async function savePreferences() {
  localStorage.setItem(KEY, JSON.stringify(preferences));
  const { waiting, finished, heat, sharedFolder, discreet } = preferences;
  await invoke('set_preferences', {
    preferences: { waiting, finished, heat, sharedFolder, discreet },
  });
}
