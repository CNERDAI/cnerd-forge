import { afterEach, expect, it, vi } from "vitest";
import { createCoalescedRefresh } from "./coalesced-refresh";
afterEach(() => vi.useRealTimers());
it("coalesces burst queries while preserving the latest state and disposing pending work", async () => {
  vi.useFakeTimers();
  let state = 0;
  const observations: number[] = [];
  const refresh = vi.fn(async () => {
    observations.push(state);
  });
  const control = createCoalescedRefresh(refresh);
  for (let ms = 0; ms < 1000; ms += 10) {
    state++;
    control.request();
    await vi.advanceTimersByTimeAsync(10);
  }
  expect(refresh.mock.calls.length).toBeLessThanOrEqual(5);
  await vi.advanceTimersByTimeAsync(250);
  expect(observations[observations.length - 1]).toBe(state);
  control.request();
  control.dispose();
  const count = refresh.mock.calls.length;
  await vi.advanceTimersByTimeAsync(1000);
  expect(refresh.mock.calls.length).toBe(count);
});
it("does not overlap an unfinished query", async () => {
  vi.useFakeTimers();
  let finish!: () => void;
  const refresh = vi.fn(
    () =>
      new Promise<void>((resolve) => {
        finish = resolve;
      }),
  );
  const control = createCoalescedRefresh(refresh);
  control.request();
  await vi.advanceTimersByTimeAsync(0);
  control.request();
  await vi.advanceTimersByTimeAsync(1000);
  expect(refresh).toHaveBeenCalledTimes(1);
  finish();
  await vi.advanceTimersByTimeAsync(0);
  expect(refresh).toHaveBeenCalledTimes(2);
  control.dispose();
  finish();
});
