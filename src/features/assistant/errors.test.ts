import { describe, expect, it } from "vitest";
import { normalizeUiError } from "./errors";

describe("normalizeUiError", () => {
  it("handles strings, Error objects, and nested Tauri command errors", () => {
    expect(normalizeUiError("Whisper backend failed")).toBe("Whisper backend failed");
    expect(normalizeUiError(new Error("audio playback failed"))).toBe("audio playback failed");
    expect(normalizeUiError({ code: "provider_error", error: { message: "Kokoro returned HTTP 503" } })).toBe("Kokoro returned HTTP 503");
    expect(normalizeUiError({ message: "  detail from Rust  " })).toBe("detail from Rust");
  });

  it("redacts credentials, bounds provider messages, and never stringifies objects", () => {
    expect(normalizeUiError({ message: "authorization: Bearer abc.def and xi-api-key: secret" })).toBe("authorization: [redacted] and xi-api-key: [redacted]");
    expect(normalizeUiError({ headers: { authorization: "Bearer secret" } })).toBe("An unexpected error occurred.");
    expect(normalizeUiError({ message: "x".repeat(600) })).toHaveLength(500);
    expect(normalizeUiError({})).not.toBe("[object Object]");
    expect(normalizeUiError("[object Object]")).not.toContain("[object Object]");
  });
});
