import { test, expect } from "bun:test";
import { advance, csv } from "../src/audit";

test("weights transfer speed by interval, keeps idle samples and excludes new tools", () => {
  const tools = [{ name: "Codex", pid: 10, cpu: 4 }];
  const first = advance(
    {},
    new Map([
      ["Codex", 300],
      ["Claude", 500],
    ]),
    tools,
    2,
  );
  const result = advance(first, new Map([["Codex", 0]]), tools, 4);
  expect(result).toEqual({
    Codex: { seconds: 6, busy: 2, bytes: 600, peak: 300 },
  });
  expect(csv(result, true)).toContain("simulated,Codex,6.00,2.00,600,100,300");
  expect(csv(result, false)).toContain("live,Codex");
  expect(advance(result, new Map(), tools, 1)).toEqual(result);
});
