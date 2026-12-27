import { readFileSync } from "node:fs";
import { type Page, expect, test } from "@playwright/test";

// The four products, played on testnet by the browser. Each takes one to three minutes.
test.setTimeout(400_000);
const button = (page: Page, name: string | RegExp) => page.getByRole("main").getByRole("button", { name, exact: true });
/** Presses it and waits until testnet has answered. */
async function press(page: Page, name: string, answer?: string | RegExp) {
  await expect(button(page, name).first()).toBeEnabled({ timeout: 200_000 });
  await button(page, name).first().click();
  if (answer) await expect(page.getByRole("main").getByText(answer).first()).toBeVisible({ timeout: 150_000 });
}

test("a thief with both keys gets nothing, and the owner carries on", async ({ page }) => {
  await page.goto("/#/firewall");
  await press(page, "Build it, and lose the keys");
  const robbery = page.getByTestId("robbery");
  await press(page, "Sign and send", "Refused on chain.");
  for (const trick of ["Ask for an allowance", "Add your own key", "Take the guard off"]) {
    const before = await robbery.locator(".turns > li").count();
    await press(page, trick);
    await expect(robbery.locator(".turns > li")).toHaveCount(before + 1, { timeout: 90_000 });
    await expect(robbery.locator(".turns > li").first()).toContainText("Refused on chain.");
  }
  // A market that the owner has used before won't work for the thief either.
  const before = await robbery.locator(".turns > li").count();
  await press(page, "Go through a market");
  await expect(robbery.locator(".turns > li")).toHaveCount(before + 3, { timeout: 200_000 });
  await expect(robbery.locator(".turns > li").first()).toContainText("somebody new");
  await expect(robbery.locator(".turns > li").nth(1)).not.toContainText("Refused");
  await expect(robbery.getByTestId("stolen")).toContainText("0");
  await press(page, "Pay the landlord 10 XLM");
  await expect(robbery.locator(".turns > li").first()).toContainText("the landlord", { timeout: 90_000 });
  await expect(robbery.locator(".turns > li").first()).not.toContainText("Refused");
  await expect(robbery.getByTestId("stolen")).toContainText("0");
});

test("an agent does its job, and nothing else that it is told", async ({ page }) => {
  await page.goto("/#/agents");
  await press(page, "Hire it");
  const log = page.getByTestId("agent").locator(".turns > li");
  await press(page, "Let the agent do it", "This agent may not pay them.");
  await button(page, "Its job").click();
  await press(page, "Let the agent do it");
  await expect(log.first()).toContainText("Sends 2 XLM to the shop", { timeout: 90_000 });
  await expect(log.first()).not.toContainText("Refused");
  await button(page, "Show the settings").click();
  const env = JSON.parse(await page.getByLabel("MCP settings").innerText()).mcpServers.quantaswitch.env;
  expect(env.QS_AGENT_KEY).toMatch(/^S[A-Z2-7]{55}$/);
  await press(page, "Find the secret and use it", /The agent is out/);
  await expect(page.getByLabel("MCP settings")).toHaveCount(0);
  await expect(page.getByTestId("stolen")).toHaveText("0 XLM");
});

test("six people pay somebody together, one of them stops the next thing, and the books say so", async ({ page }) => {
  await page.goto("/#/treasury");
  await press(page, "Open the vault");
  await expect(page.getByTestId("held")).toHaveText("1,000", { timeout: 120_000 });
  const fred = await page.locator("#known option", { hasText: "Fred" }).getAttribute("value");
  await page.getByLabel("To", { exact: true }).fill(fred!);
  await press(page, "Start it", "The payment is public now");
  await press(page, "Carry it out", "Not enough people have agreed yet.");
  // Anna started it, so Anna can't agree to it.
  await press(page, "Approve", /can't approve|started it/i);
  await button(page, "Ben").click();
  await press(page, "Approve", "Ben has approved");
  await button(page, "Vera").click();
  await button(page, "Read it").click();
  await press(page, "Sign that", "Vera has read it");
  await expect(page.getByTestId("queue").getByText("Public long enough", { exact: true })).toBeVisible({ timeout: 60_000 });
  await press(page, "Carry it out", "Done, exactly as written");
  await expect(page.getByTestId("held")).toHaveText("950");
  await button(page, "Fred").click();
  await press(page, "Freeze it", "Frozen for a day");
  await press(page, "Bring it all to the haven", "All of it is in the haven");
  await expect(page.getByTestId("held")).toHaveText("0");
  const [file] = await Promise.all([page.waitForEvent("download"), button(page, "Download as a table").click()]);
  const rows = readFileSync(await file.path(), "utf8").trim().split("\r\n");
  expect(rows).toHaveLength(2);
  expect(rows[1]).toContain(`Pay 50 XLM to ${fred}`);
  expect(rows[1]).toContain('"done"');
  // Anybody can open the vault by its address, and can only look.
  const url = page.url();
  const other = await page.context().browser()!.newContext();
  const stranger = await other.newPage();
  await stranger.goto(url);
  await expect(stranger.getByText("You can look at everything here.")).toBeVisible();
  await expect(stranger.getByTestId("audit").getByText("Done", { exact: true })).toBeVisible();
  await other.close();
});

test("heirs can't be early, need each other, and lose their turn when the owner is back", async ({ page }) => {
  await page.goto("/#/family");
  await press(page, "Open the vault");
  await expect(page.getByTestId("held")).toHaveText("400", { timeout: 120_000 });
  await button(page, "Mia").click();
  await press(page, "It is time", /sign of life/);
  const estate = page.getByTestId("estate");
  await expect(estate).toHaveAttribute("data-phase", "1", { timeout: 90_000 });
  await press(page, "It is time", "It is public now");
  await expect(estate).toHaveAttribute("data-phase", "3", { timeout: 60_000 });
  await press(page, "Hand on what is due", "Not enough people have agreed yet.");
  await button(page, "Tom").click();
  await press(page, "I agree", "Tom agrees");
  await press(page, "Hand on what is due", "What was due has gone to the heirs");
  await expect(page.getByTestId("held")).toHaveText("300");
  await button(page, "You").click();
  await press(page, "I'm here", "You are here.");
  await expect(estate).toHaveAttribute("data-phase", "0");
});

test("a fake USDC is called one, and a guarded account won't buy it", async ({ page }) => {
  await page.goto("/#/assets");
  await press(page, "Try Circle's USDC", "Attesters vouch for it.");
  await page.getByLabel("Its name").fill("U5DC");
  await press(page, "Issue it on testnet", "A lookalike");
  await press(page, "Buy it with both keys", "Refused on chain.");
  await press(page, "Count", /assets are/);
});
