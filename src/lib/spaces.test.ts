import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addFolder, inSpace, type Space } from './spaces.ts';
import type { Project, Session } from './types.ts';

const space = (...folders: string[]): Space => ({ id: 'x', name: 'X', folders });
const session = (id: string, directory: string) => ({ id, directory }) as Session;
const project = (directory: string, ...sessions: string[]) =>
  ({ directory, worktrees: [{ sessions }] }) as unknown as Project;
const ids = (items: { id: string }[]) => items.map((item) => item.id);

test('without a space, everything is shown', () => {
  const sessions = [session('a', '/w/dot/api'), session('b', '/tmp')];
  assert.deepEqual(ids(inSpace(null, sessions, []).sessions), ['a', 'b']);
});

test('shows the folder itself and everything inside it', () => {
  const sessions = [session('a', '/w/dot'), session('b', '/w/dot/api/src'), session('c', '/w')];
  assert.deepEqual(ids(inSpace(space('/w/dot'), sessions, []).sessions), ['a', 'b']);
});

test('a folder that only starts with the same name is another folder', () => {
  const sessions = [session('a', '/w/dot-old/api')];
  assert.deepEqual(inSpace(space('/w/dot'), sessions, []).sessions, []);
});

test('joins all the folders of the space', () => {
  const sessions = [session('a', '/w/dot'), session('b', '/w/games'), session('c', '/w/other')];
  assert.deepEqual(ids(inSpace(space('/w/dot', '/w/games'), sessions, []).sessions), ['a', 'b']);
});

test('a worktree outside the folder follows its project', () => {
  const sessions = [session('a', '/tmp/api-frete')];
  const shown = inSpace(space('/w/dot'), sessions, [project('/w/dot/api', 'a')]);
  assert.deepEqual(ids(shown.sessions), ['a']);
  assert.equal(shown.projects.length, 1);
});

test('shows the project of a session that is in the space', () => {
  const sessions = [session('a', '/w/dot/api-frete')];
  const projects = [project('/elsewhere/api', 'a'), project('/elsewhere/site')];
  assert.deepEqual(inSpace(space('/w/dot'), sessions, projects).projects, [projects[0]]);
});

test('the root folder contains everything', () => {
  assert.equal(inSpace(space('/'), [session('a', '/w')], []).sessions.length, 1);
});

test('adding a folder drops the slash at the end and repeated folders', () => {
  assert.deepEqual(addFolder(['/w/dot'], '/w/games/'), ['/w/dot', '/w/games']);
  assert.deepEqual(addFolder(['/w/dot'], '/w/dot/'), ['/w/dot']);
  assert.deepEqual(addFolder([], '/'), ['/']);
});
