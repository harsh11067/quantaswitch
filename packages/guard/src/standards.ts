/**
 * What SDF asks of teams that hold other people's money, held against a vault.
 * https://stellar.org/blog/ecosystem/stellar-defi-security-standards-and-best-practices
 *
 * Only what the chain proves gets a tick. The rest is listed as the team's own
 * work, because no contract can show that somebody has rehearsed a phone call.
 */
import { ROLE, type VaultPolicy, type VaultState } from "./vault.ts";

export interface Standard {
  id: string;
  /** The standard, in SDF's words where that fits. */
  asks: string;
  /** `undefined`: nothing on chain can show it. */
  ok: boolean | undefined;
  /** What this vault does about it, or what is left to do. */
  shows: string;
}

const days = (hours: number) => (hours % 24 === 0 ? `${hours / 24} ${hours === 24 ? "day" : "days"}` : `${hours} hours`);

export function standards(p: VaultPolicy, s: VaultState): Standard[] {
  const having = (bit: number) => p.members.filter((m) => m.roles & bit).length;
  const levels = p.tiers.flatMap((t) => t.levels);
  // Whoever starts a payment is one more person if nobody approves their own.
  const people = levels.length === 0 ? p.admin_approvals + +p.separate : Math.min(...levels.map((l) => l.approvals + +p.separate));
  const admins = p.admin_approvals + +p.separate;
  const stops = having(ROLE.freezer);
  const real = p.day_secs === 86_400n;
  const breaker = p.trip_percent > 0 || p.trip_count > 0;
  return [
    { id: "multisig", asks: "Multisig with meaningful thresholds", ok: people >= 2 && admins >= 2, shows: `At least ${people} ${people === 1 ? "person" : "people"} for any payment, ${admins} for the policy itself.` },
    { id: "timelock", asks: "Timelocks on non-urgent privileged changes", ok: p.admin_hours >= 24 && real, shows: `A change of the policy is public for ${days(p.admin_hours)}.${real ? "" : " This vault runs on a faster clock, for trying things out."}` },
    { id: "roles", asks: "Public documentation of every privileged role", ok: true, shows: `All ${p.members.length} members and what each may do are in the policy, on chain.` },
    { id: "emergency", asks: "Clearly scoped emergency powers", ok: stops > 0 && p.haven !== undefined, shows: stops > 0 ? `${stops} ${stops === 1 ? "member" : "members"} can freeze and reject${p.haven ? ", and send everything to the haven. Nowhere else." : ". There is no haven yet."}` : "Nobody can freeze the vault." },
    { id: "breaker", asks: "Circuit breakers and emergency pauses", ok: breaker && stops > 0, shows: breaker ? `Freezes by itself${p.trip_percent ? ` when ${p.trip_percent}% of a day's budget has left` : ""}${p.trip_percent && p.trip_count ? " or" : ""}${p.trip_count ? ` after ${p.trip_count} payments in a day` : ""}.` : "No automatic breaker." },
    { id: "tested", asks: "Build them, test them, and know who can pull the lever", ok: s.stops.length > 0, shows: s.stops.length > 0 ? "Somebody has pulled the lever, so it is known to work." : "Nobody has ever frozen this vault. Do it once, on a quiet day." },
    { id: "limits", asks: "Automatic limits on how fast funds can leave", ok: p.tiers.length > 0 && p.first_hours >= 24 && real, shows: `${p.tiers.length} ${p.tiers.length === 1 ? "token has" : "tokens have"} daily levels. A new payee waits ${days(p.first_hours)}.` },
    { id: "verify", asks: "Independent check of what is signed", ok: having(ROLE.verifier) > 0 && p.verify !== 0, shows: having(ROLE.verifier) > 0 && p.verify !== 0 ? "Dangerous intents need a reader with other software." : "Everybody trusts the same screen." },
    { id: "monitoring", asks: "Real-time on-chain monitoring and alerting", ok: undefined, shows: "Add the vault to a watchtower, and make sure that its messages wake somebody up." },
    { id: "custody", asks: "Hardware key storage, geographically distributed signers", ok: undefined, shows: "Decide where each member's key lives. The chain can't see it." },
    { id: "rotation", asks: "Rehearsed signer rotation", ok: undefined, shows: "Replace a member once before you have to. It takes one policy intent." },
    { id: "response", asks: "Incident lead, escalation path, a report within about 48 hours", ok: undefined, shows: "Write down who is called at three in the morning." },
    { id: "audit", asks: "A published audit of the code that runs", ok: undefined, shows: "This vault's code has no independent audit yet. Don't call it production-ready." },
    { id: "bounty", asks: "A disclosure policy and a bug bounty", ok: undefined, shows: "Publish where to report a problem." },
    { id: "buffer", asks: "A capital buffer of about 5%", ok: undefined, shows: "Set it aside somewhere this vault can't reach." },
  ];
}
