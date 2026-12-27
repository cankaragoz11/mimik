/**
 * Mimik opened by Windows at sign-in: nobody may be able to press Start, so
 * control turns on by itself. A webcam is often not ready right after sign-in,
 * hence the retries.
 */
export interface StartupSteps {
  /** Opens the camera; false when it is not available (yet). */
  camera: () => Promise<boolean>;
  /** True once the user took over (pressed something, or control already runs). */
  cancelled: () => boolean;
  /** Turns control on after a countdown of this many seconds. */
  start: (seconds: number) => void;
  sleep: (ms: number) => Promise<void>;
}

/** Long enough for a helper at the desk to cancel, short enough to wait for. */
export const STARTUP_COUNTDOWN_S = 10;
const TRIES = 12;
const RETRY_MS = 5000;

export async function startAfterSignIn({ camera, cancelled, start, sleep }: StartupSteps): Promise<boolean> {
  for (let i = 0; i < TRIES; i++) {
    if (i > 0) await sleep(RETRY_MS);
    if (cancelled()) return false;
    if (await camera()) {
      if (cancelled()) return false;
      start(STARTUP_COUNTDOWN_S);
      return true;
    }
  }
  return false;
}
