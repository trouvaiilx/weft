/**
 * Theme change as a water droplet: the new theme spreads in a circle from the
 * point the user clicked, its edge softening as it widens, like a drop landing
 * on still water. Built on the View Transitions API, so the old and new themes
 * are real snapshots of the app and nothing is redrawn by hand.
 *
 * Falls back to an instant switch where the API is missing (older WebKit,
 * jsdom) and whenever motion is reduced.
 */

export interface DropletOrigin {
  x: number;
  y: number;
}

type ViewTransitionLike = {
  ready: Promise<void>;
  finished: Promise<void>;
};

type DocumentWithViewTransition = Document & {
  startViewTransition?: (update: () => void) => ViewTransitionLike;
};

const DURATION_MS = 820;
// Fast impact, long settle: the spread decelerates the way a ripple does.
const EASING = "cubic-bezier(0.16, 1, 0.3, 1)";
// The fully opaque core as a share of the radius; the rest is the soft edge.
const CORE_RATIO = 0.82;

/** Where a click happened, or the control's centre when it came from the keyboard. */
export function dropletOriginFromEvent(event: {
  clientX: number;
  clientY: number;
  detail: number;
  currentTarget: EventTarget | null;
}): DropletOrigin {
  if (event.detail > 0 && (event.clientX !== 0 || event.clientY !== 0)) {
    return { x: event.clientX, y: event.clientY };
  }
  const target = event.currentTarget;
  if (target instanceof Element) {
    const rect = target.getBoundingClientRect();
    return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 };
  }
  return { x: window.innerWidth / 2, y: window.innerHeight / 2 };
}

export function runDropletTransition(
  origin: DropletOrigin | null,
  update: () => void,
  options: { reducedMotion: boolean }
): void {
  const doc = document as DocumentWithViewTransition;
  if (!origin || options.reducedMotion || typeof doc.startViewTransition !== "function") {
    update();
    return;
  }

  const root = document.documentElement;
  const { x, y } = origin;
  const reach = Math.hypot(
    Math.max(x, window.innerWidth - x),
    Math.max(y, window.innerHeight - y)
  );
  // The soft edge must clear the farthest corner before the animation ends.
  const endRadius = Math.ceil(reach / CORE_RATIO) + 2;

  root.style.setProperty("--droplet-x", `${x}px`);
  root.style.setProperty("--droplet-y", `${y}px`);
  root.dataset.themeTransition = "droplet";

  let transition: ViewTransitionLike;
  try {
    transition = doc.startViewTransition.call(doc, update);
  } catch {
    delete root.dataset.themeTransition;
    update();
    return;
  }

  transition.ready
    .then(() => {
      root.animate(
        { "--droplet-r": ["0px", `${endRadius}px`] } as PropertyIndexedKeyframes,
        {
          duration: DURATION_MS,
          easing: EASING,
          fill: "both",
          pseudoElement: "::view-transition-new(root)",
        }
      );
    })
    .catch(() => {
      // A skipped transition still applied the update; nothing to animate.
    });

  transition.finished.finally(() => {
    delete root.dataset.themeTransition;
    root.style.removeProperty("--droplet-x");
    root.style.removeProperty("--droplet-y");
  });
}
