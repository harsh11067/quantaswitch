import type { Alert, AlertSink } from "./types.ts";

async function post(url: string, body: unknown, what: string): Promise<void> {
  const res = await fetch(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(10_000),
  });
  if (!res.ok) throw new Error(`${what} answered ${res.status}`);
}

export const consoleSink: AlertSink = async (a) => console.log(`[${a.severity}] ${a.text}`);
export const webhook = (url: string): AlertSink => (a) => post(url, a, "webhook");

const MARK = { info: "🟢", warning: "🟠", critical: "🔴" };
/**
 * An alert as Telegram's HTML. A phone can't show 56 characters nicely, so an
 * address becomes a link that leads to all of it: its two ends alone are easy
 * to imitate.
 */
export const telegramHtml = (a: Pick<Alert, "severity" | "text">, network = "testnet"): string =>
  `${MARK[a.severity]} ${a.text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(
    /\b[CG][A-Z2-7]{55}\b/g,
    (id) => `<a href="https://stellar.expert/explorer/${network}/${id[0] === "C" ? "contract" : "account"}/${id}">${id.slice(0, 6)}…${id.slice(-6)}</a>`,
  )}`;
export const telegram = (token: string, chat: string, network = "testnet"): AlertSink => (a) =>
  post(`https://api.telegram.org/bot${token}/sendMessage`, { chat_id: chat, text: telegramHtml(a, network), parse_mode: "HTML", link_preview_options: { is_disabled: true } }, "Telegram");
