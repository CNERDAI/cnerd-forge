export function createCoalescedRefresh(
  refresh: () => Promise<unknown>,
  intervalMs = 250,
) {
  let disposed = false;
  let pending = false;
  let running = false;
  let lastStarted = -Infinity;
  let timer: ReturnType<typeof setTimeout> | undefined;
  function schedule() {
    if (disposed || running || timer !== undefined || !pending) return;
    timer = setTimeout(
      () => {
        timer = undefined;
        if (disposed) return;
        pending = false;
        running = true;
        lastStarted = Date.now();
        void Promise.resolve()
          .then(refresh)
          .catch(() => undefined)
          .finally(() => {
            running = false;
            schedule();
          });
      },
      Math.max(0, intervalMs - (Date.now() - lastStarted)),
    );
  }
  return {
    request() {
      pending = true;
      schedule();
    },
    dispose() {
      disposed = true;
      pending = false;
      clearTimeout(timer);
      timer = undefined;
    },
  };
}
