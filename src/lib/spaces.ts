import type { Project, Session } from './types';

/** A named group of folders, used to show only part of the sessions. */
export interface Space {
  id: string;
  name: string;
  folders: string[];
  /** GitHub account in `gh`. Without one, GitHub is never contacted. */
  account?: string | null;
}

const contains = ({ folders }: Space, directory: string) =>
  folders.some(
    (folder) => directory === folder || directory.startsWith(folder === '/' ? '/' : `${folder}/`),
  );

/**
 * A worktree may live outside the folder of its project, so a session and its
 * project are shown together when either one is in the space.
 */
export function inSpace(space: Space | null, sessions: Session[], projects: Project[]) {
  if (!space) return { sessions, projects };
  const uses = (project: Project, session: Session) =>
    project.worktrees.some((worktree) => worktree.sessions.includes(session.id));
  const shown = sessions.filter(
    (session) =>
      contains(space, session.directory) ||
      projects.some((project) => contains(space, project.directory) && uses(project, session)),
  );
  return {
    sessions: shown,
    projects: projects.filter(
      (project) =>
        contains(space, project.directory) || shown.some((session) => uses(project, session)),
    ),
  };
}

export function addFolder(folders: string[], folder: string): string[] {
  const clean = folder.replace(/\/+$/, '') || '/';
  return folders.includes(clean) ? folders : [...folders, clean];
}
