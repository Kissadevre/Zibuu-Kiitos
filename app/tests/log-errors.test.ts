import { afterEach, expect, it, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { app, vault } from "../src/api";

afterEach(clearMocks);

function record(failure: unknown) {
  const messages: string[] = [];
  mockIPC((cmd, args) => {
    if (cmd === "app_log") { messages.push((args as { message: string }).message); return; }
    throw failure;
  });
  return messages;
}

it("reports a failed command by name and cause, never its arguments", async () => {
  const messages = record({ code: "wrong_password", detail: "wrong master password" });
  await expect(vault.unlock("my-secret-password", false)).rejects.toMatchObject({ code: "wrong_password" });
  await vi.waitFor(() => expect(messages).toHaveLength(1));
  expect(messages[0]).toMatch(/^vault_unlock failed after \d+ ms: wrong_password: wrong master password$/);
});

it("drops the value Tauri quotes when an argument is invalid", async () => {
  const messages = record('invalid args `text` for command `clipboard_write`: invalid type: string "my-secret"');
  await expect(app.copy("my-secret")).rejects.toBeTruthy();
  await vi.waitFor(() => expect(messages).toHaveLength(1));
  expect(messages[0]).not.toContain("my-secret");
});
