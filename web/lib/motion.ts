// The poster you press grows into the game's page. Uses the browser's own view transitions;
// browsers without them, and people who asked for less motion, just get the page.

type Hint = { title: string; cover_url?: string | null };

// What we already know about a game, so its page can show the poster before the API answers.
const hints = new Map<string, Hint>();
export const rememberGame = (slug: string, hint: Hint) => void hints.set(slug, hint);
export const gameHint = (slug: string) => hints.get(slug);

let arrived: (() => void) | null = null;
/** The new page is on screen (called by AppShell). */
export function pageArrived() {
  arrived?.();
  arrived = null;
}

export function growPoster(poster: HTMLElement | null, go: () => void) {
  if (!poster || !document.startViewTransition || matchMedia("(prefers-reduced-motion: reduce)").matches) return go();
  poster.style.viewTransitionName = "game-poster";
  document.documentElement.classList.add("morphing");
  const t = document.startViewTransition(() => {
    poster.style.viewTransitionName = "";
    go();
    // Never hold the screen for long if the page is slow.
    return new Promise<void>((done) => {
      arrived = done;
      setTimeout(done, 500);
    });
  });
  t.ready.catch(() => {});
  t.finished.finally(() => document.documentElement.classList.remove("morphing"));
}
