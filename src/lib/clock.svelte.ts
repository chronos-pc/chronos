/*
 * The time in unix seconds, ticking every second: the countdowns (an unblock or a
 * switch-off that waits) read it and follow on their own.
 */
export const clock = $state({ now: Math.floor(Date.now() / 1000) });

if (typeof window !== 'undefined') {
  setInterval(() => {
    clock.now = Math.floor(Date.now() / 1000);
  }, 1000);
}
