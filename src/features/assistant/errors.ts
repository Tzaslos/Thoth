const SECRET_PATTERNS = [
  /(authorization\s*[:=]\s*)(?:Bearer\s+)?[^\s,;]+/gi,
  /(Bearer\s+)[A-Za-z0-9._~+/-]+=*/gi,
  /((?:xi-api-key|api[_-]?key|access[_-]?token|secret)\s*[:=]\s*)[^\s,;]+/gi,
];

function safeMessage(value: string): string {
  let message = value.replace(/\0/g, "").replace(/\[object Object\]/gi, "").trim();
  for (const pattern of SECRET_PATTERNS) message = message.replace(pattern, "$1[redacted]");
  return message.slice(0, 500);
}

function extract(value: unknown, depth: number): string | undefined {
  if (depth > 4 || value == null) return undefined;
  if (typeof value === "string") return safeMessage(value) || undefined;
  if (value instanceof Error) return safeMessage(value.message) || undefined;
  if (typeof value !== "object") return undefined;
  const object = value as Record<string, unknown>;
  for (const key of ["message", "error", "reason", "detail", "details", "errorMessage"]) {
    const message = extract(object[key], depth + 1);
    if (message) return message;
  }
  return undefined;
}

export function normalizeUiError(value: unknown, fallback = "An unexpected error occurred."): string {
  return extract(value, 0) ?? fallback;
}
