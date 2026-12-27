/**
 * Records the demo video from the real app on testnet, with a voice. Nothing
 * in it is staged: waiting is cut out, and every cut says so. Needs the built
 * app on APP_URL, Chromium in CHROMIUM_PATH, ffmpeg in FFMPEG, the built
 * qs-verify in QS_VERIFY, the spoken lines in VOICE (scripts/demo-voice.py)
 * and the alerts of a drill in ALERTS (ALERTS=<file> npm run drill:warden).
 * The terminal on screen shows what qs-verify has really printed for the
 * request on the page.
 *
 *   npm run app:build && npx vite preview app &
 *   APP_URL=http://127.0.0.1:4173 tsx scripts/record-demo.ts out.mp4
 *
 * With SHOTS=folder it also takes the README's screenshots on the way.
 */
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type Locator, chromium } from "@playwright/test";

const out = process.argv[2] ?? "demo.mp4";
const url = process.env.APP_URL ?? "http://127.0.0.1:4173";
const FPS = 30;
const silent = join(mkdtempSync(join(tmpdir(), "qs-")), "silent.mp4");
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined, args: ["--disable-3d-apis", "--hide-scrollbars", "--force-device-scale-factor=1.5"] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5 });
page.setDefaultTimeout(180_000);

const encoder = spawn(process.env.FFMPEG ?? "ffmpeg", ["-y", "-loglevel", "error", "-f", "image2pipe", "-c:v", "mjpeg", "-r", `${FPS}`, "-i", "-", "-vf", "scale=1920:1080:flags=lanczos", "-c:v", "libx264", "-preset", "veryfast", "-crf", "17", "-pix_fmt", "yuv420p", silent], { stdio: ["pipe", "inherit", "inherit"] });
let latest: Buffer | undefined;
let rolling = false;
let frames = 0;
const cast = await page.context().newCDPSession(page);
cast.on("Page.screencastFrame", (f) => {
  latest = Buffer.from(f.data, "base64");
  void cast.send("Page.screencastFrameAck", { sessionId: f.sessionId }).catch(() => {});
});
await cast.send("Page.startScreencast", { format: "jpeg", quality: 92, maxWidth: 1920, maxHeight: 1080 });
let due = performance.now();
const clock = setInterval(() => {
  // Catches up after a slow moment, so that a second stays a second.
  for (; due <= performance.now(); due += 1_000 / FPS)
    if (rolling && latest) {
      encoder.stdin.write(latest);
      frames++;
    }
}, 1_000 / FPS);

const wait = (s: number) => page.waitForTimeout(s * 1_000);
const overlay = () =>
  page.evaluate(() => {
    if (document.getElementById("rec-css")) return;
    const css = document.createElement("style");
    css.id = "rec-css";
    css.textContent = `
      #rec-say { position: fixed; left: 50%; bottom: 22px; z-index: 99; width: max-content; max-width: 860px; transform: translateX(-50%); padding: 12px 26px; border-radius: 14px; background: rgba(8,6,20,.93); border: 1px solid rgba(214,200,255,.4); color: #fff; font: 500 21px/1.4 var(--sans); text-align: center; text-wrap: balance; transition: opacity .25s; pointer-events: none }
      #rec-say:empty { opacity: 0 }
      #rec-card { position: fixed; inset: 0; z-index: 100; display: grid; place-content: center; gap: 18px; text-align: center; background: linear-gradient(rgba(8,6,20,.62), rgba(8,6,20,.82)), url(/scene/hero.webp) center/cover; opacity: 0; transition: opacity .5s; pointer-events: none; color: #fff }
      #rec-card b { font: 400 84px/1.02 var(--serif); letter-spacing: -.025em } #rec-card span { font: 500 26px/1.5 var(--sans); color: #e4dbf8; max-width: 900px; margin: auto }
      #rec-cut { position: fixed; left: 50%; top: 84px; z-index: 99; transform: translateX(-50%); padding: 6px 16px; border-radius: 99px; background: #ffcf8a; color: #1a1030; font: 600 15px/1.4 var(--sans); opacity: 0; transition: opacity .3s; pointer-events: none }
      #rec-alerts { position: fixed; inset: 0; z-index: 97; display: grid; place-content: center; gap: 16px; padding: 0 0 90px; background: rgba(8,6,20,.86); color: #fff; opacity: 0; transition: opacity .4s; pointer-events: none }
      #rec-alerts h3 { margin: 0; font: 400 34px/1.1 var(--serif); text-align: center } #rec-alerts small { font: 500 16px/1.4 var(--sans); color: #ffcf8a; text-align: center }
      #rec-alerts p { width: 760px; margin: 0; padding: 16px 20px; border-radius: 6px 18px 18px 18px; background: #1d1838; border: 1px solid #4a4180; font: 500 19px/1.5 var(--sans); overflow-wrap: anywhere; transition: opacity .4s, transform .4s } #rec-alerts p.off { opacity: 0; transform: translateY(14px) } #rec-alerts a { color: #b9a5ff }
      #rec-term { position: fixed; right: 28px; top: 92px; z-index: 98; width: 760px; max-height: 520px; overflow: hidden; margin: 0; padding: 40px 22px 18px; border-radius: 14px; background: #07060f; border: 1px solid #6f62a8; box-shadow: 0 24px 80px #000; color: #e9e4ff; font: 500 14.5px/1.5 ui-monospace, monospace; white-space: pre-wrap; overflow-wrap: anywhere; pointer-events: none }
      #rec-term::before { content: "a separate program: qs-verify"; position: absolute; left: 22px; top: 12px; color: #ffcf8a; font-size: 13px }
      #rec-dot { position: fixed; left: 0; top: 0; z-index: 101; width: 26px; height: 26px; margin: -13px; border-radius: 50%; background: rgba(255,207,138,.4); border: 2px solid #ffcf8a; opacity: 0; transition: transform .55s cubic-bezier(.3,.8,.3,1), opacity .3s; transform: translate(1100px, 640px); pointer-events: none }
      #rec-alerts a { white-space: nowrap }
      .turns > li:first-child { border-radius: 10px; background: rgba(255,207,138,.13); box-shadow: 0 0 0 10px rgba(255,207,138,.13) }`;
    document.head.append(css);
    for (const id of ["rec-say", "rec-card", "rec-dot", "rec-cut", "rec-alerts"]) document.body.append(Object.assign(document.createElement("div"), { id, ariaHidden: "true" }));
  });
const caption = (text: string) => page.evaluate((t) => void (document.getElementById("rec-say")!.textContent = t), text);
const LINES = JSON.parse(readFileSync(new URL("./demo-lines.json", import.meta.url), "utf8")) as Record<string, string[]>;
const voice = process.env.VOICE ?? "voice";
/** Length of a 16-bit mono WAV, in seconds. */
const seconds = (id: string) => {
  const wav = readFileSync(`${voice}/${id}.wav`);
  return (wav.length - 44) / wav.readUInt32LE(28);
};
const spoken: { id: string; at: number; until: number }[] = [];
/** The film's own time. It stands still while waiting is cut out. */
const film = () => frames / FPS;
/** Lets the voice finish, up to `early` seconds before its end. */
const heard = async (early = 0) => {
  while (film() < (spoken.at(-1)?.until ?? 0) - early) await wait(0.03);
};
const say = async (id: string, early = 0) => {
  await heard(-0.35);
  const at = film();
  spoken.push({ id, at, until: at + seconds(id) });
  await caption(LINES[id]![0]!);
  await heard(early);
};
const card = (title: string, text: string) =>
  page.evaluate(([t, x]) => {
    const c = document.getElementById("rec-card")!;
    c.replaceChildren(Object.assign(document.createElement("b"), { textContent: t }), Object.assign(document.createElement("span"), { textContent: x }));
    c.style.opacity = "1";
    document.getElementById("rec-dot")!.style.opacity = "0";
  }, [title, text] as const);
/** The alerts of a real drill, exactly as the tower writes them for Telegram. */
const alerts = JSON.parse(readFileSync(process.env.ALERTS ?? "alerts.json", "utf8")) as string[];
const messages = async (texts: string[]) => {
  await page.evaluate((all) => {
    const box = document.getElementById("rec-alerts")!;
    // Our own tower wrote these, and it escapes everything else.
    box.innerHTML = `<h3>What the watchtower sends to Telegram</h3><small>The alerts of a drill on testnet, word for word</small>${all.map((t) => `<p class="off">${t}</p>`).join("")}`;
    box.style.opacity = "1";
  }, texts);
  await wait(0.5);
};
const message = (n: number) => page.evaluate((i) => document.querySelectorAll("#rec-alerts p")[i]!.classList.remove("off"), n);
const noMessages = async () => {
  await page.evaluate(() => void (document.getElementById("rec-alerts")!.style.opacity = "0"));
  await wait(0.5);
};
/** What the separate program printed, or nothing to take the terminal away. */
const terminal = (text?: string) =>
  page.evaluate((t) => {
    document.getElementById("rec-term")?.remove();
    if (t) document.body.append(Object.assign(document.createElement("pre"), { id: "rec-term", textContent: t }));
  }, text);
const key = join(mkdtempSync(join(tmpdir(), "qs-")), "key");
const verifier = (input: string | undefined, ...args: string[]) =>
  execFileSync(process.env.QS_VERIFY ?? "qs-verify", [...args, "--key", key], { input, encoding: "utf8", stdio: ["pipe", "pipe", "pipe"] });
const uncover = () =>
  page.evaluate(() => {
    document.getElementById("rec-card")!.style.opacity = "0";
  });
const show = async (l: Locator, block: "center" | "start" = "center") => {
  // A page that redraws interrupts a smooth scroll, so look whether it arrived.
  let before = Number.NaN;
  for (let i = 0; i < 4; i++) {
    const at = await l.evaluate((e, b) => {
      (e as HTMLElement).style.scrollMarginTop = "110px"; // the menu stays on top
      e.scrollIntoView({ behavior: "smooth", block: b });
      return scrollY;
    }, block);
    if (at === before) break;
    before = at;
    await wait(0.7);
    const off = await l.evaluate((e, b) => {
      const r = e.getBoundingClientRect();
      return Math.abs(b === "start" ? r.top - 110 : r.top + r.height / 2 - innerHeight / 2);
    }, block);
    if (off < 40) break;
  }
};
/** Says so if the captions cover what a line is about. */
const uncovered = async (l: Locator, what: string) => {
  const [row, words] = [await l.boundingBox(), await page.locator("#rec-say").boundingBox()];
  if (!row || !words || row.y + row.height > words.y) console.log(`covered: ${what}`);
};
const click = async (l: Locator) => {
  await l.waitFor();
  await show(l);
  const box = (await l.boundingBox())!;
  await page.evaluate(([x, y]) => {
    const dot = document.getElementById("rec-dot")!;
    dot.style.transform = `translate(${x}px, ${y}px)`;
    dot.style.opacity = "1";
  }, [box.x + box.width / 2, box.y + box.height / 2] as const);
  await wait(0.6);
  await l.click();
  setTimeout(() => void page.evaluate(() => void (document.getElementById("rec-dot")!.style.opacity = "0")).catch(() => {}), 700);
};
const button = (name: string) => page.getByRole("button", { name, exact: true });
/** A picture without captions, taken while the film pauses. */
const shot = async (name: string) => {
  if (!process.env.SHOTS) return;
  const was = rolling;
  rolling = false;
  const hide = (v: string) => page.evaluate((x) => ["rec-say", "rec-dot", "rec-cut"].forEach((id) => (document.getElementById(id)!.style.visibility = x)), v);
  await hide("hidden");
  await page.screenshot({ path: `${process.env.SHOTS}/${name}.jpg`, type: "jpeg", quality: 84 });
  await hide("visible");
  await wait(0.3);
  rolling = was;
};
/** Leaves out the wait for the network, and says so. */
const badge = (text: string) =>
  page.evaluate((t) => {
    const e = document.getElementById("rec-cut")!;
    if (t) e.textContent = t;
    e.style.opacity = t ? "1" : "0";
  }, text);
let badges = 0;
const cut = async (until: () => Promise<unknown>) => {
  await wait(0.5);
  const from = Date.now();
  rolling = false;
  await until();
  // What was said before the wait doesn't belong to what comes after it.
  if (film() >= (spoken.at(-1)?.until ?? 0) - 0.5) await caption("");
  const waited = Math.round((Date.now() - from) / 1_000);
  if (waited > 1) await badge(`${waited} s of waiting for testnet cut`);
  await wait(0.4);
  rolling = true;
  const mine = ++badges;
  setTimeout(() => void (mine === badges && badge("").catch(() => {})), 2_200);
};

const go = async (hash: string) => {
  await heard(-0.4);
  await caption("");
  await page.evaluate((h) => void (location.hash = h), `#/${hash}`);
  await wait(1);
  await page.evaluate(() => scrollTo(0, 0));
};
const main = page.getByRole("main");
const pressed = (name: string) => main.getByRole("button", { name, exact: true }).first();
/** Presses it once testnet is ready for it. */
const press = async (name: string) => {
  await main.locator(`button:text-is("${name}"):enabled`).first().waitFor();
  await click(pressed(name));
};
/** One more move in a list of what has happened, and a line about it. */
const turn = async (list: Locator, name: string, line: string) => {
  const before = await list.count();
  await press(name);
  await cut(() => list.nth(before).waitFor());
  await show(list.first());
  await say(line, 0.5);
  await uncovered(list.first(), line);
};

await page.goto(url);
await page.waitForTimeout(2_500);
await overlay();
await card("The account is the firewall", "QuantaSwitch, for Stellar");
await wait(1);
rolling = true;
await wait(0.6);
await say("open");
await page.evaluate(() => void (location.hash = "#/firewall"));
await wait(0.4);
await uncover();
await say("why", 1);
await press("Build it, and lose the keys");
const robbery = page.getByTestId("robbery");
const turns = robbery.locator(".turns > li");
await cut(() => robbery.locator('button:text-is("Sign and send"):enabled').waitFor());
await show(robbery, "start");
await say("lose", 0.6);
await turn(turns, "Sign and send", "pay");
await turn(turns, "Ask for an allowance", "allowance");
{
  // Three steps: the owner says what they will do, does it a day later, and then comes the thief.
  const before = await turns.count();
  await press("Go through a market");
  await cut(() => turns.nth(before + 2).waitFor());
  await show(turns.first());
  await say("market", 0.4);
}
await turn(turns, "Take the guard off", "unguard");
await shot("firewall");
await turn(turns, "Pay the landlord 10 XLM", "rent");
await turn(turns, "Fool the second reader, too", "fooled");

await heard(-0.3);
await caption("");
await messages([alerts.find((a) => a.includes("has announced: Send 900 XLM"))!, alerts.find((a) => a.includes("Warden: called it off"))!]);
await say("tower", 0.8);
await message(0);
await wait(1);
setTimeout(() => void message(1), 5_200);
await say("tower2");
await wait(1.2);
await noMessages();
await turn(turns, "Let a guardian press stop", "stop");

await go("agents");
await say("agent", 2.5);
await press("Hire it");
const agent = page.getByTestId("agent");
await cut(() => agent.locator('button:text-is("Let the agent do it"):enabled').waitFor());
await show(agent, "start");
await wait(0.8);
const did = agent.locator(".turns > li");
await turn(did, "Let the agent do it", "agent2");
await shot("agents");
await press("Its job");
await turn(did, "Let the agent do it", "agent3");

await go("treasury");
await press("Open the vault");
await cut(() => page.getByTestId("held").getByText("1,000").waitFor());
await show(page.getByTestId("held"), "start");
await say("team", 5.5);
await page.getByLabel("To", { exact: true }).fill((await page.locator("#known option", { hasText: "Fred" }).getAttribute("value"))!);
await press("Start it");
await cut(() => main.getByText("The payment is public now").first().waitFor());
await press("Carry it out");
await cut(() => main.getByText("Not enough people have agreed yet.").first().waitFor());
await show(page.getByTestId("queue"));
await wait(1.8);
await shot("treasury");
await press("Fred");
await say("team2", 1.4);
await press("Freeze it");
await cut(() => main.getByText("Frozen for a day").first().waitFor());
await wait(1);
await press("Bring it all to the haven");
await cut(() => main.getByText("All of it is in the haven").first().waitFor());
await say("team3");

await go("assets");
await page.getByLabel("Its name").fill("USDC");
await wait(0.5);
await press("Issue it on testnet");
await cut(() => page.getByTestId("verdict").first().waitFor());
await show(page.getByTestId("verdict").first());
await say("fake", 0.4);
await press("Buy it with both keys");
await cut(() => main.getByText("Refused on chain.").first().waitFor());
await show(main.getByText("Refused on chain.").first());
await say("fake2");
await wait(0.6);
await shot("assets");

await go("shield");
await page.getByLabel("What keygen has printed").fill(verifier(undefined, "keygen"));
await show(page.getByTestId("handoff"), "start");
await wait(0.6);
await click(button("Build the account"));
await cut(() => page.locator('button:text-is("Sign as the owner"):enabled').waitFor());
await show(page.locator(".screen"));
await say("lie", 0.4);
await click(button("Sign as the owner"));
const request = page.getByTestId("request");
await request.waitFor();
await terminal(`$ qs-verify inspect request.txt\n\n${verifier(await request.inputValue(), "inspect").trim()}`);
await say("lie2");
await wait(1.6);
await shot("shield");
await terminal();

await go("lab");
await say("lab");
await wait(1);
await shot("lab");

await go("radar");
await wait(0.4);
await show(page.getByText("49.1", { exact: false }).first());
await say("radar");
await wait(0.6);
await shot("radar");

await go("lifeboat");
await say("boat", 0.5);
await click(button("Put someone to sleep"));
const voyage = page.getByTestId("voyage");
await cut(() => button("Break Ed25519").waitFor());
await say("boat2", 1.5);
await click(button("Break Ed25519"));
await cut(() => button("Carry it to the haven").waitFor());
await click(button("Carry it to the haven"));
await cut(() => page.getByText("XLM are safe,").waitFor());
await show(voyage, "start");
await say("boat3");
await wait(1);
await shot("lifeboat");

await go("proof");
await wait(0.4);
await say("proof", 4);
await click(button("Check them all now"));
await heard();
await say("limits");
await wait(1);
await shot("proof");
await caption("");
await card("The account can still say no", "quantaswitch.vercel.app   ·   github.com/harsh11067/quantaswitch");
await wait(0.7);
await say("close");
await caption("");
await wait(2.5);
rolling = false;
clearInterval(clock);
encoder.stdin.end();
await once(encoder, "close");
await browser.close();

// The voice goes where the film was when each line began.
const inputs = spoken.flatMap(({ id }) => ["-i", `${voice}/${id}.wav`]);
const laid = spoken.map(({ at }, i) => `[${i + 1}:a]aresample=48000,adelay=${Math.round(at * 1_000)}:all=1[v${i}]`);
const mix = `${laid.join(";")};${spoken.map((_, i) => `[v${i}]`).join("")}amix=inputs=${spoken.length}:normalize=0,apad,loudnorm=I=-16:TP=-1.5:LRA=11,aresample=48000[a]`;
execFileSync(process.env.FFMPEG ?? "ffmpeg", ["-y", "-loglevel", "error", "-i", silent, ...inputs, "-filter_complex", mix, "-map", "0:v", "-map", "[a]", "-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-ac", "2", "-t", `${film()}`, "-movflags", "+faststart", out], { stdio: "inherit" });

// Captions as a file of their own, for the video's page.
const stamp = (t: number) => new Date(t * 1_000).toISOString().slice(11, 23).replace(".", ",");
writeFileSync(out.replace(/\.mp4$/, ".srt"), spoken.map(({ id, at, until }, i) => `${i + 1}\n${stamp(at)} --> ${stamp(until)}\n${LINES[id]![0]}\n`).join("\n"));
console.log(`${out}: ${Math.floor(film() / 60)}:${`${Math.round(film() % 60)}`.padStart(2, "0")}, ${spoken.length} lines`);
