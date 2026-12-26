/**
 * Why a vault's contract would refuse a policy, in words, before anybody pays
 * for finding out. Follows `sound` in the contract, which decides.
 */
import { FLAG } from "./model.ts";
import { ROLE, type VaultPolicy, type Will } from "./vault.ts";

const LIMIT = { members: 16, tiers: 8, levels: 4, payees: 24, callable: 12, heirs: 8, stages: 6 };
const ALL_ROLES = Object.values(ROLE).reduce((a, b) => a | b, 0);
const twice = (list: string[]) => new Set(list).size !== list.length;
const within = (n: number, low: number, high: number) => Number.isInteger(n) && n >= low && n <= high;

export function policyProblems(p: VaultPolicy): string[] {
  const out: string[] = [];
  const say = (bad: boolean, text: string) => void (bad && out.push(text));
  const having = (bit: number) => p.members.filter((m) => m.roles & bit).length;
  const levels = p.tiers.flatMap((t) => t.levels);
  const most = (f: (l: (typeof levels)[number]) => number) => Math.max(0, ...levels.map(f));

  say(p.members.length > LIMIT.members, `A vault has at most ${LIMIT.members} members.`);
  say(twice(p.members.map((m) => m.who)), "Two members have the same address.");
  say(p.members.some((m) => m.roles === 0 || m.roles > ALL_ROLES), "Every member needs at least one role.");
  say(p.members.some((m) => m.roles & ROLE.verifier && m.roles !== ROLE.verifier), "A reader can't have another role. Whoever reads for the others must not want anything.");
  say(having(ROLE.initiator) === 0, "Somebody has to be able to start a payment.");
  say(p.tiers.length > LIMIT.tiers, `A vault has levels for at most ${LIMIT.tiers} tokens.`);
  say(twice(p.tiers.map((t) => t.token)), "A token has its levels twice.");
  for (const t of p.tiers) {
    const bad = t.levels.length === 0 || t.levels.length > LIMIT.levels || t.levels.some((l, i) => l.upto <= 0n || l.approvals < 1 || (i > 0 && (l.upto <= t.levels[i - 1]!.upto || l.approvals < t.levels[i - 1]!.approvals || l.hours < t.levels[i - 1]!.hours)));
    say(bad, "A higher level needs a higher amount, and never fewer approvals or less time.");
  }
  const outsider = p.members.some((m) => m.roles & ROLE.initiator && !(m.roles & ROLE.approver));
  const approvers = having(ROLE.approver) - +(p.separate && !outsider);
  const admins = having(ROLE.admin) - +p.separate;
  say(most((l) => l.approvals) > approvers, `The highest level needs ${most((l) => l.approvals)} approvals, but only ${Math.max(0, approvers)} members could give one${p.separate ? " to a payment they didn't start" : ""}.`);
  say(!within(p.admin_approvals, 1, Math.max(0, admins)), `Changing the policy needs ${p.admin_approvals} admins, but only ${Math.max(0, admins)} could agree${p.separate ? " to a change they didn't start" : ""}.`);
  say(p.admin_approvals < most((l) => l.approvals) || p.admin_hours < most((l) => l.hours) || p.admin_hours < p.first_hours, "Changing the policy must never be easier than a payment.");
  say(!within(p.admin_hours, 1, 720), "A change of the policy waits between an hour and 30 days.");
  say(p.payees.length > LIMIT.payees || p.callable.length > LIMIT.callable, "The lists are too long.");
  say(p.tiers.some((t) => p.callable.includes(t.token)), "A token with levels can't be on the list of contracts.");
  say((p.verify & ~FLAG.all) !== 0 || (p.verify !== 0 && having(ROLE.verifier) === 0), "Somebody has to be the reader, or nothing dangerous could ever happen.");
  say((p.trip_percent !== 0 && !within(p.trip_percent, 10, 100)) || (p.trip_count !== 0 && p.trip_count < 3), "The breaker trips between 10 and 100 percent, or after three payments or more.");
  say(p.verified_only && p.passport === undefined, "Only a passport can say which assets are verified.");
  say(p.day_secs < 24n || p.day_secs > 86_400n, "A day lasts between 24 seconds and 24 hours.");
  say(p.will.length > 1, "There is only one will.");
  for (const w of p.will) out.push(...willProblems(p, w));
  return out;
}

function willProblems(p: VaultPolicy, w: Will): string[] {
  const out: string[] = [];
  const say = (bad: boolean, text: string) => void (bad && out.push(text));
  const friends = p.members.filter((m) => m.roles & ROLE.freezer && !w.heirs.some((h) => h.who === m.who)).length;
  say(w.heirs.length === 0 || w.heirs.length > LIMIT.heirs || twice(w.heirs.map((h) => h.who)), `A will names between one and ${LIMIT.heirs} heirs, each once.`);
  say(w.heirs.some((h) => h.bps <= 0) || w.heirs.reduce((n, h) => n + h.bps, 0) !== 10_000, "The heirs' shares have to add up to 100%.");
  const rising = w.stages.every((s, i) => s.bps > (w.stages[i - 1]?.bps ?? 0) && (i === 0 || s.after_days > w.stages[i - 1]!.after_days));
  say(w.stages.length === 0 || w.stages.length > LIMIT.stages || !rising || w.stages.at(-1)!.bps !== 10_000 || w.stages.at(-1)!.after_days > 3_650, "Each stage hands out more than the one before, and the last one everything.");
  say(!within(w.silent_days, 1, 3_650) || !within(w.contest_days, 1, 365), "Silence lasts between a day and ten years, and the call after it between a day and a year.");
  say(!within(w.confirms, 1, w.heirs.length + friends), `${w.confirms} people would have to agree, but only ${w.heirs.length + friends} can.`);
  say(w.pulse.length > 1, "Only one everyday account can show that the owner is alive.");
  return out;
}
