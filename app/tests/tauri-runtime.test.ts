// @vitest-environment node
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

// The packaged app runs under Tauri's security settings, which the browser
// mock does not reproduce. `freezePrototype` freezes Object.prototype before
// any script runs; xterm.js and ECharts assign `toString`/`constructor` at
// module load and fail under it (the terminal stayed blank in 1.0.0).
const conf = JSON.parse(
  readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
);
const lazyModules = [
  "@xterm/xterm",
  "@xterm/addon-webgl",
  "echarts/core",
  "echarts/charts",
  "echarts/components",
  "@codemirror/view",
  "@codemirror/state",
  "@codemirror/merge",
  "@codemirror/language",
  "yaml",
];

describe("tauri runtime", () => {
  it.each(lazyModules)("%s loads under the configured security settings", (mod) => {
    const freeze = conf.app.security.freezePrototype === true;
    const code = `${freeze ? "Object.freeze(Object.prototype);" : ""}await import(${JSON.stringify(mod)});`;
    expect(() =>
      execFileSync(process.execPath, ["--input-type=module", "-e", code], {
        cwd: fileURLToPath(new URL("..", import.meta.url)),
        stdio: "pipe",
      }),
    ).not.toThrow();
  });

  // Allowing the command without addresses rejects every link (1.3.0).
  it("opens web links, and only web links", () => {
    const { permissions } = JSON.parse(readFileSync(new URL("../src-tauri/capabilities/default.json", import.meta.url), "utf8"));
    const opener = permissions.filter((p: string | { identifier: string }) => (typeof p === "string" ? p : p.identifier).startsWith("opener:"));
    expect(opener).toEqual([{ identifier: "opener:allow-open-url", allow: [{ url: "https://*" }, { url: "http://*" }] }]);
  });
});
