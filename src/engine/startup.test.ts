import { describe, expect, it, vi } from 'vitest';
import { startAfterSignIn, STARTUP_COUNTDOWN_S } from './startup';

const steps = (camera: () => Promise<boolean>, cancelled = () => false) => ({
  camera: vi.fn(camera),
  cancelled,
  start: vi.fn(),
  sleep: vi.fn(async () => {}),
});

describe('start after Windows sign-in', () => {
  it('counts down as soon as the camera is ready', async () => {
    const s = steps(async () => true);
    expect(await startAfterSignIn(s)).toBe(true);
    expect(s.start).toHaveBeenCalledExactlyOnceWith(STARTUP_COUNTDOWN_S);
    expect(s.sleep).not.toHaveBeenCalled();
  });

  it('waits for a camera that shows up late', async () => {
    let n = 0;
    const s = steps(async () => ++n === 4);
    expect(await startAfterSignIn(s)).toBe(true);
    expect(s.sleep).toHaveBeenCalledTimes(3);
  });

  it('gives up without a camera instead of trying forever', async () => {
    const s = steps(async () => false);
    expect(await startAfterSignIn(s)).toBe(false);
    expect(s.camera.mock.calls.length).toBeLessThan(20);
    expect(s.start).not.toHaveBeenCalled();
  });

  it('stays out of the way once the user takes over', async () => {
    let taken = false;
    const s = steps(
      async () => {
        taken = true; // pressed Stop while the camera was opening
        return true;
      },
      () => taken,
    );
    expect(await startAfterSignIn(s)).toBe(false);
    expect(s.start).not.toHaveBeenCalled();
  });
});
