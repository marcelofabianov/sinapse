import { invoke } from '@tauri-apps/api/core';

const KEY = 'sinapse.preferences';
const DEFAULTS = {
  waiting: true,
  finished: true,
  heat: true,
  sharedFolder: true,
  discreet: false,
};

function load(): typeof DEFAULTS {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) ?? '{}') };
  } catch {
    return { ...DEFAULTS };
  }
}

export const preferences = $state(load());

/** Notifications are sent by the backend, which needs to know the choices. */
export async function savePreferences() {
  localStorage.setItem(KEY, JSON.stringify(preferences));
  await invoke('set_preferences', { preferences: $state.snapshot(preferences) });
}
