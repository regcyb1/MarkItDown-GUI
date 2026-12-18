// Run with: node --test app/tests
const test = require("node:test");
const assert = require("node:assert");
const { makeLatestGuard } = require("../ui/latest.js");

test("a stale preview render is ignored after a newer one starts", async () => {
  const guard = makeLatestGuard();
  let shown = "";
  const render = async (text, delay) => {
    const t = guard.next();
    await new Promise((r) => setTimeout(r, delay));
    if (guard.isCurrent(t)) shown = text;
  };
  const slowA = render("A", 30); // selection A starts rendering
  await render("", 0); // Clear (or selecting B) supersedes it
  await slowA;
  assert.strictEqual(shown, "");
});
