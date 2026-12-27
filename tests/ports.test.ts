import { test, expect } from "bun:test";
import { category, connections, endpoint, type Flow } from "../src/ports";
const flow: Flow = {
  name: "Browser",
  id: "a",
  pid: 42,
  local: "10.0.0.1:51234",
  local_port: 51234,
  remote: "192.0.2.1:443",
  bytes_in: 0,
  bytes_out: 0,
  rateIn: 0,
  rateOut: 0,
};
test("recognizes dev tools and suppresses unrelated listeners", () => {
  for (const name of [
    "T3 Code (Beta)",
    "python3.12",
    "node",
    "Code Helper",
    "com.docker.backend",
  ])
    expect(category(name)).toBe("Dev tools");
  for (const name of [
    "AirPlay Receiver",
    "rapportd",
    "CursorUIViewService",
    "Chrome",
    "birdwatch",
  ])
    expect(category(name)).toBeNull();
  expect(category("Claude Helper")).toBe("Agents");
});
test("labels only supported remote evidence and excludes loopback", () => {
  expect(connections([flow], [], [], [])).toEqual([]);
  expect(connections([flow], [], [], ["dev@192.0.2.1"])[0].group).toBe(
    "VPS / SSH",
  );
  expect(
    connections([{ ...flow, name: "Google Drive" }], [], [], [])[0].group,
  ).toBe("Cloud storage");
  expect(
    connections(
      [{ ...flow, name: "ssh", remote: "192.0.2.9:2222" }],
      [],
      [],
      [],
    )[0].group,
  ).toBe("VPS / SSH");
  expect(
    connections([{ ...flow, remote: "2001:db8::2.22" }], [], [], [])[0].port,
  ).toBe(22);
  for (const remote of [
    "::1.443",
    "[::1]:443",
    "127.0.0.1:443",
    "::ffff:127.0.0.1.443",
  ])
    expect(
      connections([{ ...flow, name: "node", remote }], [], [], []),
    ).toEqual([]);
  expect(endpoint("2001:db8::2.443")).toEqual({
    host: "2001:db8::2",
    port: 443,
  });
});
