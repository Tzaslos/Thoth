export function isValidHex(value: string): boolean {
  return /^#[\da-fA-F]{6}$/.test(value.trim());
}

function rgb(hex: string): [number, number, number] {
  const value = isValidHex(hex) ? hex.slice(1) : "101211";
  return [0, 2, 4].map((offset) => Number.parseInt(value.slice(offset, offset + 2), 16) / 255) as [number, number, number];
}

function linearize(value: number): number {
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

function delinearize(value: number): number {
  const channel = value <= 0.0031308 ? value * 12.92 : 1.055 * Math.max(0, value) ** (1 / 2.4) - 0.055;
  return Math.round(Math.min(1, Math.max(0, channel)) * 255);
}

export function relativeLuminance(hex: string): number {
  const [r, g, b] = rgb(hex).map(linearize);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrastRatio(first: string, second: string): number {
  const [lighter, darker] = [relativeLuminance(first), relativeLuminance(second)].sort((a, b) => b - a);
  return (lighter + 0.05) / (darker + 0.05);
}

export function readableForeground(background: string): string {
  return contrastRatio(background, "#000000") >= contrastRatio(background, "#FFFFFF") ? "#000000" : "#FFFFFF";
}

type Oklch = { l: number; c: number; h: number };

function toOklch(hex: string): Oklch {
  const [r, g, b] = rgb(hex).map(linearize);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const b2 = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { l: L, c: Math.hypot(a, b2), h: Math.atan2(b2, a) };
}

function fromOklch({ l, c, h }: Oklch): string {
  const a = c * Math.cos(h);
  const b = c * Math.sin(h);
  const l1 = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m1 = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s1 = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const channels = [
    4.0767416621 * l1 - 3.3077115913 * m1 + 0.2309699292 * s1,
    -1.2684380046 * l1 + 2.6097574011 * m1 - 0.3413193965 * s1,
    -0.0041960863 * l1 - 0.7034186147 * m1 + 1.707614701 * s1,
  ];
  return `#${channels.map(delinearize).map((value) => value.toString(16).padStart(2, "0")).join("")}`.toUpperCase();
}

export function mixOklch(first: string, second: string, amount: number): string {
  const a = toOklch(first);
  const b = toOklch(second);
  let delta = b.h - a.h;
  if (delta > Math.PI) delta -= Math.PI * 2;
  if (delta < -Math.PI) delta += Math.PI * 2;
  return fromOklch({
    l: a.l + (b.l - a.l) * amount,
    c: a.c + (b.c - a.c) * amount,
    h: a.h + delta * amount,
  });
}

export function deriveAccent(accent: string, dark: boolean, lightnessOffset: number): string {
  const color = toOklch(accent);
  return fromOklch({ ...color, l: Math.min(0.94, Math.max(0.18, color.l + (dark ? lightnessOffset : -lightnessOffset))) });
}

export function adjustForContrast(foreground: string, background: string, minimum = 3): string {
  if (contrastRatio(foreground, background) >= minimum) return foreground.toUpperCase();
  const original = toOklch(foreground);
  let best: { hex: string; distance: number } | undefined;
  for (let index = 0; index <= 100; index += 1) {
    const lightness = index / 100;
    const candidate = fromOklch({ ...original, l: lightness });
    const distance = Math.abs(lightness - original.l);
    if (distance < (best?.distance ?? Infinity) && contrastRatio(candidate, background) >= minimum) best = { hex: candidate, distance };
  }
  if (best) return best.hex;
  const black = "#000000";
  const white = "#FFFFFF";
  return contrastRatio(black, background) >= contrastRatio(white, background) ? black : white;
}
