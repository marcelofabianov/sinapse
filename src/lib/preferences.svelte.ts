import { invoke } from '@tauri-apps/api/core';
import type { Space } from './spaces';

const KEY = 'sinapse.preferences';
const DEFAULTS = {
  waiting: true,
  finished: true,
  heat: true,
  sharedFolder: true,
  pullChecks: true,
  pullReview: true,
  pullConflict: true,
  quota: true,
  discreet: false,
  spaces: [] as Space[],
  /** Id of the space on screen. `null` shows everything. */
  space: null as string | null,
  open: { quotas: true, hardware: true, sessions: true, worktrees: false, timeline: false, mcp: false },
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

/** The backend sends the notifications and asks GitHub, so it needs the choices. */
export async function savePreferences() {
  localStorage.setItem(KEY, JSON.stringify(preferences));
  const { spaces, space: _, open: __, ...notices } = $state.snapshot(preferences);
  await invoke('set_preferences', { preferences: notices });
  await invoke('set_github', {
    bindings: spaces.flatMap(({ account, folders }) =>
      account ? folders.map((folder) => ({ folder, account })) : [],
    ),
  });
}
