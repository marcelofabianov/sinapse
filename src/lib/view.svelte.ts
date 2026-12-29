import { preferences } from './preferences.svelte';
import { inSpace } from './spaces';
import { live } from './store.svelte';

/** What is on screen: everything, or only the chosen space. */
class View {
  space = $derived(preferences.spaces.find((space) => space.id === preferences.space) ?? null);
  #shown = $derived(inSpace(this.space, live.sessions, live.projects));
  sessions = $derived(this.#shown.sessions);
  projects = $derived(this.#shown.projects);
}
export const view = new View();
