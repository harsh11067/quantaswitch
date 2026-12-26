/** Tickers that a hurried eye takes for the same. Follows `asset-passport`. */
const LOOKS: Record<string, string> = { "0": "O", "1": "I", L: "I", "2": "Z", "3": "E", "4": "A", "5": "S", "6": "G", "7": "T", "8": "B" };
export const foldTicker = (code: string): string => [...code.toUpperCase()].map((c) => LOOKS[c] ?? c).join("");
export const looksLike = (a: string, b: string): boolean => foldTicker(a) === foldTicker(b);
