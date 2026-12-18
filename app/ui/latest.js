// Guard for async UI updates: only the most recent request may apply its result.
// Usage: const t = guard.next(); await work(); if (guard.isCurrent(t)) apply();
function makeLatestGuard() {
  let current = 0;
  return { next: () => ++current, isCurrent: (t) => t === current };
}
if (typeof module !== "undefined") module.exports = { makeLatestGuard };
