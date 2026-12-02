import { match, doesNotMatch } from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

test("the public event page links to the reservation site", async () => {
  const html = await readFile(new URL("../dist-public/index.html", import.meta.url), "utf8");

  match(html, /<a\b[^>]*href="https:\/\/sakura-seats\.pages\.dev\/"[^>]*>\s*チケットを予約/);
  doesNotMatch(html, /href="\/buy"/);
});
