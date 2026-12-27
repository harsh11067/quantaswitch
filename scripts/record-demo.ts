/**
 * Records the demo video from the real app on testnet. Nothing in it is
 * staged: waiting is cut out, and every cut says so. Needs the built app on
 * APP_URL, Chromium in CHROMIUM_PATH, ffmpeg in FFMPEG and the built
 * qs-verify in QS_VERIFY. The terminal on screen shows what that program has
 * really printed for the request on the page.
 *
 *   npm run app:build && npx vite preview app &
 *   APP_URL=http://127.0.0.1:4173 tsx scripts/record-demo.ts out.mp4
 *
 * With SHOTS=folder it also takes the README's screenshots on the way.
 */
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type Locator, chromium } from "@playwright/test";

const out = process.argv[2] ?? "demo.mp4";
const url = process.env.APP_URL ?? "http://127.0.0.1:4173";
const FPS = 20;
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined, args: ["--disable-3d-apis", "--hide-scrollbars", "--force-device-scale-factor=1.5"] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1.5 });
page.setDefaultTimeout(180_000);

const encoder = spawn(process.env.FFMPEG ?? "ffmpeg", ["-y", "-loglevel", "error", "-f", "image2pipe", "-c:v", "mjpeg", "-r", `${FPS}`, "-i", "-", "-vf", "scale=1920:1080:flags=lanczos", "-c:v", "libx264", "-preset", "veryfast", "-crf", "21", "-pix_fmt", "yuv420p", "-movflags", "+faststart", out], { stdio: ["pipe", "inherit", "inherit"] });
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
      #rec-say { position: fixed; left: 50%; bottom: 22px; z-index: 99; width: max-content; max-width: 1080px; transform: translateX(-50%); padding: 14px 26px; border-radius: 14px; background: rgba(8,6,20,.93); border: 1px solid rgba(214,200,255,.4); color: #fff; font: 500 21px/1.4 var(--sans); text-align: center; text-wrap: balance; transition: opacity .25s; pointer-events: none }
      #rec-say:empty { opacity: 0 }
      #rec-card { position: fixed; inset: 0; z-index: 100; display: grid; place-content: center; gap: 18px; text-align: center; background: linear-gradient(rgba(8,6,20,.62), rgba(8,6,20,.82)), url(/scene/hero.webp) center/cover; opacity: 0; transition: opacity .5s; pointer-events: none; color: #fff }
      #rec-card b { font: 400 84px/1.02 var(--serif); letter-spacing: -.025em } #rec-card span { font: 500 26px/1.5 var(--sans); color: #e4dbf8; max-width: 900px; margin: auto }
      #rec-term { position: fixed; right: 28px; top: 92px; z-index: 98; width: 760px; max-height: 520px; overflow: hidden; margin: 0; padding: 40px 22px 18px; border-radius: 14px; background: #07060f; border: 1px solid #6f62a8; box-shadow: 0 24px 80px #000; color: #e9e4ff; font: 500 14.5px/1.5 ui-monospace, monospace; white-space: pre-wrap; overflow-wrap: anywhere; pointer-events: none }
      #rec-term::before { content: "a separate program: qs-verify"; position: absolute; left: 22px; top: 12px; color: #ffcf8a; font-size: 13px }
      #rec-dot { position: fixed; left: 0; top: 0; z-index: 101; width: 26px; height: 26px; margin: -13px; border-radius: 50%; background: rgba(255,207,138,.4); border: 2px solid #ffcf8a; transition: transform .55s cubic-bezier(.3,.8,.3,1), box-shadow .2s; transform: translate(1100px, 640px); pointer-events: none }`;
    document.head.append(css);
    for (const id of ["rec-say", "rec-card", "rec-dot"]) document.body.append(Object.assign(document.createElement("div"), { id, ariaHidden: "true" }));
  });
const say = (text: string) => page.evaluate((t) => void (document.getElementById("rec-say")!.textContent = t), text);
const card = async (title: string, text: string, s: number) => {
  await page.evaluate(([t, x]) => {
    const c = document.getElementById("rec-card")!;
    c.replaceChildren(Object.assign(document.createElement("b"), { textContent: t }), Object.assign(document.createElement("span"), { textContent: x }));
    c.style.opacity = "1";
    document.getElementById("rec-dot")!.style.opacity = "0";
  }, [title, text] as const);
  await wait(s);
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
    document.getElementById("rec-dot")!.style.opacity = "1";
  });
const show = async (l: Locator, block: "center" | "start" = "center") => {
  await l.evaluate((e, b) => {
    (e as HTMLElement).style.scrollMarginTop = "110px"; // the menu stays on top
    e.scrollIntoView({ behavior: "smooth", block: b });
  }, block);
  await wait(0.7);
};
const click = async (l: Locator) => {
  await l.waitFor();
  await show(l);
  const box = (await l.boundingBox())!;
  await page.evaluate(([x, y]) => void (document.getElementById("rec-dot")!.style.transform = `translate(${x}px, ${y}px)`), [box.x + box.width / 2, box.y + box.height / 2] as const);
  await wait(0.6);
  await l.click();
};
const button = (name: string) => page.getByRole("button", { name, exact: true });
/** A picture without captions, taken while the film pauses. */
const shot = async (name: string) => {
  if (!process.env.SHOTS) return;
  const was = rolling;
  rolling = false;
  const hide = (v: string) => page.evaluate((x) => ["rec-say", "rec-dot"].forEach((id) => (document.getElementById(id)!.style.visibility = x)), v);
  await hide("hidden");
  await page.screenshot({ path: `${process.env.SHOTS}/${name}.jpg`, type: "jpeg", quality: 84 });
  await hide("visible");
  await wait(0.3);
  rolling = was;
};
/** Leaves out the wait for the network, and says so. */
const cut = async (until: () => Promise<unknown>, note: string) => {
  await wait(1.2);
  const from = Date.now();
  rolling = false;
  await until();
  const waited = Math.round((Date.now() - from) / 1_000);
  await say(waited > 1 ? `${note} (${waited} s of waiting cut)` : note);
  await wait(0.4);
  rolling = true;
};

const go = async (hash: string) => {
  await say("");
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
/** The next line in a list of what has happened. */
const turn = async (list: Locator, name: string, note: string, s: number) => {
  const before = await list.count();
  await press(name);
  await cut(() => list.nth(before).waitFor(), note);
  await show(list.first());
  await wait(s);
};

await page.goto(url);
await page.waitForTimeout(2_500);
await overlay();
await card("The account is the firewall", "QuantaSwitch, for Stellar. Every step is a real transaction on testnet.", 0.8);
rolling = true;
await wait(3.2);
await uncover();

await go("firewall");
await say("On most accounts, whoever has the key has the money. So take this account with 500 XLM. The thief gets every key.");
await wait(2.5);
await press("Build it, and lose the keys");
const robbery = page.getByTestId("robbery");
const turns = robbery.locator(".turns > li");
await cut(() => robbery.locator('button:text-is("Sign and send"):enabled').waitFor(), "It is OpenZeppelin's smart account, unchanged, with our guard on it.");
await show(robbery, "start");
await wait(3);
await turn(turns, "Sign and send", "Two valid signatures, and the account says no. It has never paid this person.", 3.2);
await turn(turns, "Ask for an allowance", "The usual trick of a wallet drainer: refused.", 2);
await turn(turns, "Add your own key", "A key of their own, by the back door: refused.", 2);
await turn(turns, "Take the guard off", "And the firewall can't be switched off either, without days in public.", 2.6);
await shot("firewall");
await turn(turns, "Pay the landlord 10 XLM", "Meanwhile the owner pays the rent, at once, as always.", 3);
await turn(turns, "Fool the second reader, too", "Say the thief fools the second device as well. All they get is an announcement that everyone can see.", 3.5);
await turn(turns, "Let a guardian press stop", "One guardian stops it. A guardian can say no, and can never spend.", 3.5);

await go("agents");
await say("An AI agent can be talked into anything. So it gets a purpose, and not a key to everything.");
await wait(3);
await press("Hire it");
const agent = page.getByTestId("agent");
await cut(() => agent.locator('button:text-is("Let the agent do it"):enabled').waitFor(), "It may pay one shop, two coins at a time, until tomorrow.");
await show(agent, "start");
await wait(2.5);
const did = agent.locator(".turns > li");
await turn(did, "Let the agent do it", "A web page tells it to pay the thief. It obeys, and the account refuses.", 3.5);
await shot("agents");
await press("Its job");
await turn(did, "Let the agent do it", "Its real job goes through. Your own agent can have this key, over MCP.", 3.2);

await go("treasury");
await say("A team's money: six people, and no key that can move it alone.");
await wait(2.5);
await press("Open the vault");
await cut(() => page.getByTestId("held").getByText("1,000").waitFor(), "The more leaves in a day, the more people and time it takes.");
await show(page.getByTestId("held"), "start");
await wait(2);
await page.getByLabel("To", { exact: true }).fill((await page.locator("#known option", { hasText: "Fred" }).getAttribute("value"))!);
await press("Start it");
await cut(() => main.getByText("The payment is public now").first().waitFor(), "Anna starts a payment. Everybody can see it, and what it still needs.");
await wait(2.5);
await press("Carry it out");
await cut(() => main.getByText("Not enough people have agreed yet.").first().waitFor(), "Anna alone can't make it.");
await show(page.getByTestId("queue"));
await wait(3);
await shot("treasury");
await press("Fred");
await press("Freeze it");
await cut(() => main.getByText("Frozen for a day").first().waitFor(), "Fred thinks that keys were stolen. Fred's only right is to say no.");
await wait(1.5);
await press("Bring it all to the haven");
await cut(() => main.getByText("All of it is in the haven").first().waitFor(), "And to bring everything to one place: home.");
await wait(3);

await go("assets");
await say("Anybody can issue an asset called USDC. We counted 610 that aren't Circle's, by name or by look.");
await wait(3.5);
await page.getByLabel("Its name").fill("U5DC");
await press("Issue it on testnet");
await cut(() => page.getByTestId("verdict").first().waitFor(), "This one is ours, seconds old. The passport already knows what it is.");
await show(page.getByTestId("verdict").first());
await wait(3);
await press("Buy it with both keys");
await cut(() => main.getByText("Refused on chain.").first().waitFor(), "A guarded account won't buy it, whatever its owner signs.");
await show(main.getByText("Refused on chain.").first());
await wait(2.8);
await shot("assets");

await go("shield");
await say("And if the web page itself lies? A second program reads what you really sign. It belongs on another device.");
await page.getByLabel("What keygen has printed").fill(verifier(undefined, "keygen"));
await show(page.getByTestId("handoff"), "start");
await wait(2);
await click(button("Build the account"));
await cut(() => page.locator('button:text-is("Sign as the owner"):enabled').waitFor(), "This page lies on purpose. It shows 50 XLM to Alice.");
await show(page.locator(".screen"));
await wait(2.5);
await click(button("Sign as the owner"));
const request = page.getByTestId("request");
await request.waitFor();
await terminal(`$ qs-verify inspect request.txt\n\n${verifier(await request.inputValue(), "inspect").trim()}`);
await say("The request says 900 XLM, to somebody who isn't Alice. Without this program's signature, the account refuses.");
await wait(6.5);
await shot("shield");
await terminal();

await go("lab");
await say("Twelve famous thefts, run again on testnet: 5,340 XLM gone without our shield, 42 with it.");
await wait(5);
await shot("lab");

await go("radar");
await say("And one day a quantum computer signs with your key. Ed25519 alone guards 49.1 billion XLM on Mainnet. We counted every account.");
await wait(1);
await show(page.getByText("49.1", { exact: false }).first());
await wait(5);
await shot("radar");

await go("lifeboat");
await say("Our accounts already know their post-quantum key. For the ordinary accounts of today there is a lifeboat.");
await wait(2);
await click(button("Put someone to sleep"));
const voyage = page.getByTestId("voyage");
await cut(() => button("Break Ed25519").waitFor(), "The owner signed once, and is now asleep. Then Ed25519 breaks. Here it is a simulation.");
await wait(2.5);
await click(button("Break Ed25519"));
await cut(() => button("Carry it to the haven").waitFor(), "The canary has tripped. Now anyone may carry the money, and only to one place.");
await click(button("Carry it to the haven"));
await cut(() => page.getByText("XLM are safe,").waitFor(), "More than 9,900 XLM are in a post-quantum account. The owner is still asleep.");
await show(voyage, "start");
await wait(4);
await shot("lifeboat");

await go("proof");
await say("Every claim is a transaction. This page checks them again from your browser, and so does npm run verify.");
await wait(1);
await click(button("Check them all now"));
await wait(4.5);
await shot("proof");
await say("");
await card("The account is the firewall", "github.com/harsh11067/quantaswitch · Testnet only, not audited", 4.5);
rolling = false;
clearInterval(clock);
encoder.stdin.end();
await once(encoder, "exit");
await browser.close();
console.log(`${out}: ${(frames / FPS).toFixed(0)} seconds`);
