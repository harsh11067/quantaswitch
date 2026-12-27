import { useState } from "react";
import { Id } from "../console/ui.tsx";
import { d } from "../lib/config.ts";
import accountCode from "../snippets/account.ts?raw";
import canaryCode from "../snippets/canary.rs?raw";
import guardCode from "../snippets/guard.ts?raw";
import ozCode from "../snippets/openzeppelin.ts?raw";
import vaultCode from "../snippets/vault.ts?raw";
import { Choice, Copy, Page, type PageProps } from "./Page.tsx";

const REPO = "https://github.com/harsh11067/quantaswitch";
/** The snippets are real files, checked and run. Only this path differs. */
const fromRoot = (code: string) => code.replaceAll("../../../", "./").trim();

const CLI = `git clone ${REPO}.git quantaswitch
cd quantaswitch && npm ci

npm run quanta -- init                       # a new account, armed with ML-DSA-65
npm run quanta -- status
npm run quanta -- canary status              # both real canaries
npm run quanta -- scan <any Stellar address>
npm run quanta -- migrate begin
npm run quanta -- migrate finalize           # deletes the Ed25519 key`;

const AGENT = `git clone ${REPO}.git quantaswitch && cd quantaswitch && npm ci

# The settings for Claude, Cursor or any other MCP client:
{
  "mcpServers": {
    "quantaswitch": {
      "command": "node",
      "args": ["/path/to/quantaswitch/packages/agent/src/main.ts"],
      "env": {
        "QS_ACCOUNT": "C…    the guarded account",
        "QS_AGENT_KEY": "S…  the agent's own key, never an owner's",
        "QS_RULE": "1        the number of its rule on the account"
      }
    }
  }
}`;

const TABS = [["guard", "Guard an account"], ["vault", "Share a vault"], ["agent", "Hire an agent"], ["sdk", "TypeScript"], ["oz", "OpenZeppelin"], ["canary", "Your own contract"], ["cli", "Command line"]] as const;
const CODE = {
  guard: { code: fromRoot(guardCode), title: "Put a firewall into a smart account", text: "The guard is a policy for OpenZeppelin's smart accounts. Their code stays untouched. This opens such an account on testnet, pays somebody the owner knows, and is refused when it pays a stranger with both owner keys. Save it in the repository's root and start it with npx tsx." },
  vault: { code: fromRoot(vaultCode), title: "A vault that needs several people", text: "Anna starts a payment, Ben approves it, and then anybody may carry it out. The file funds everybody from Friendbot, so it runs as it is." },
  agent: { code: AGENT, title: "A wallet for software that can be fooled", text: "A small server that speaks MCP, the protocol most AI agents use. It offers two tools: read the mandate, and pay. The account checks every payment, so an agent that goes around the server gets the same answers. The Agents page hires one for you and fills in these settings." },
  sdk: { code: fromRoot(accountCode), title: "Arm an account and switch it", text: "The whole life of an account in one file. It funds itself from Friendbot, so it runs as it is. Save it in the repository's root and start it with npx tsx." },
  oz: { code: fromRoot(ozCode), title: "Protect an OpenZeppelin account", text: "Two small contracts plug into OpenZeppelin's smart accounts: a verifier for ML-DSA signatures and a policy that watches the canaries. The account's own code stays untouched. Install the policy on every rule that a classical key can satisfy, because an attacker picks the weakest." },
  canary: { code: canaryCode.trim(), title: "Ask the canary from your contract", text: "Any Soroban contract can read a canary. Decide beforehand what should stop when it trips: withdrawals, upgrades, or every Ed25519 signature." },
  cli: { code: CLI, title: "Try it from a terminal", text: "Needs Node 22.13 or newer. No secrets, no wallet. Keys for testnet are kept in .quanta/, readable only by you." },
};

export default function Build({ look, ready, param }: PageProps) {
  const [tab, setTab] = useState<keyof typeof CODE>(param && param in CODE ? (param as keyof typeof CODE) : "guard");
  const { code, title, text } = CODE[tab];
  return (
    <Page
      title="Build on it" look={look} ready={ready} view={["ceremony", 0.12]}
      lead="The guard, the passport and the canaries are public: no owner, no fee, no permission to ask for. Take one piece, or the whole account."
    >
      <section className="panel wide" aria-label="Code">
        <Choice label="What are you building with?" options={TABS} value={tab} onChange={setTab} />
        <h2>{title}</h2>
        <p>{text}</p>
        <pre className="code tall" tabIndex={0} aria-label={title}>{code}</pre>
        <div className="row">
          <Copy text={code}>Copy the code</Copy>
          <a href={REPO} target="_blank" rel="noreferrer" className="link small">Open the repository</a>
        </div>
        {tab !== "cli" && tab !== "canary" && tab !== "agent" && <p className="small">The packages aren't on npm yet. Clone the repository and run <code className="mono">npm ci</code>.</p>}
      </section>
      <div className="cols">
        <section className="panel">
          <h2>On testnet</h2>
          <dl className="facts" data-testid="contracts">
            {([
              ["Guard", d.v4.guard], ["Asset passport", d.v4.passport], ["Module registry", d.v4.modules], ["Second reader", d.v4.witness],
              ["Account factory", d.factory], ["Ed25519 canary", d.canary_ed25519], ["P-256 canary", d.canary_p256],
              ["ML-DSA verifier", d.mldsa_verifier], ["Canary policy", d.canary_policy],
            ] as const).map(([name, id]) => (
              <div key={id} style={{ display: "contents" }}><dt>{name}</dt><dd><Id id={id} /></dd></div>
            ))}
          </dl>
          <p className="small">None of them can be upgraded, paused or closed by anyone. The passport and the registry only collect what attesters and auditors sign. Testnet is reset now and then, and the addresses change with it.</p>
        </section>
        <section className="panel">
          <h2>Around the contracts</h2>
          <dl className="stages">
            <dt>Sponsor</dt><dd>Pays the fees, so that a user holds no Ed25519 key at all. <code className="mono">npm run sponsor</code></dd>
            <dt>Tower</dt><dd>Watches accounts and shared vaults, tells you what somebody has announced, and calls off a theft if you made it a guardian. <code className="mono">npm run watchtower</code></dd>
            <dt>Radar</dt><dd>The scanner and migration planner as an HTTP service. <code className="mono">npm run radar</code></dd>
          </dl>
          <p className="small">Anyone can run these. None of them can spend from an account.</p>
        </section>
      </div>
    </Page>
  );
}
