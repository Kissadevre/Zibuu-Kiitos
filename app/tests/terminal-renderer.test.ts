import { describe, expect, it } from "vitest";
import { useWebglRenderer } from "../src/utils/terminal";

describe("terminal renderer", () => {
  it("uses WebGL only in Chromium webviews", () => {
    const webview2 =
      "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";
    const wkwebview =
      "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)";
    const webkitgtk =
      "Mozilla/5.0 (X11; Ubuntu; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
    expect(useWebglRenderer(webview2)).toBe(true);
    expect(useWebglRenderer(wkwebview)).toBe(false);
    expect(useWebglRenderer(webkitgtk)).toBe(false);
  });
});
