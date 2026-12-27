import { describe, expect, it } from 'vitest';
import { takeFrame, LOW_POWER_FPS } from './vision';

/** Feeds camera frames through the check and returns how many per second get processed. */
function processed(frameMs: number, maxFps: number, jitter = 0): number {
  let due = -Infinity;
  let n = 0;
  for (let i = 0; i * frameMs < 10_000; i++) {
    const now = i * frameMs + (i % 2 ? jitter : 0);
    const next = takeFrame(due, now, maxFps);
    if (next === null) continue;
    due = next;
    n++;
  }
  return n / 10;
}

describe('power saving', () => {
  it('normally looks at every camera frame', () => {
    expect(processed(1000 / 30, Infinity)).toBeCloseTo(30, 0);
    expect(processed(1000 / 60, Infinity)).toBeCloseTo(60, 0);
  });

  it('looks at about 15 frames a second, whatever the camera sends', () => {
    expect(processed(1000 / 30, LOW_POWER_FPS)).toBeCloseTo(15, 0);
    expect(processed(1000 / 30, LOW_POWER_FPS, 6)).toBeCloseTo(15, 0);
    expect(processed(1000 / 60, LOW_POWER_FPS)).toBeCloseTo(15, 0);
    expect(processed(1000 / 20, LOW_POWER_FPS)).toBeCloseTo(15, 0);
    expect(processed(1000 / 24, LOW_POWER_FPS)).toBeCloseTo(15, 0);
  });

  it('never skips when a dark room already slows the camera down to 15', () => {
    expect(processed(1000 / 15, LOW_POWER_FPS)).toBeCloseTo(15, 0);
    expect(processed(1000 / 15, LOW_POWER_FPS, 5)).toBeCloseTo(15, 0);
  });
});
