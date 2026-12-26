import { type ErrorNames, type QuantaSwitch, unwrap } from "@quantaswitch/sdk";
import { contract } from "@stellar/stellar-sdk";
import { GUARD_SPEC, MODULES_SPEC, OUTCOME_SPEC, OZ_WALLET_SPEC, PASSPORT_SPEC, VAULT_SPEC, WITNESS_SPEC } from "./specs.generated.ts";

export const guardSpecs = {
  guard: new contract.Spec(GUARD_SPEC),
  vault: new contract.Spec(VAULT_SPEC),
  passport: new contract.Spec(PASSPORT_SPEC),
  modules: new contract.Spec(MODULES_SPEC),
  witness: new contract.Spec(WITNESS_SPEC),
  outcome: new contract.Spec(OUTCOME_SPEC),
  wallet: new contract.Spec(OZ_WALLET_SPEC),
};
export type GuardSpec = keyof typeof guardSpecs;

const table = (s: contract.Spec) => new Map(s.errorCases().map((c) => [c.value, String(c.name)]));
export const GUARD_ERRORS = table(guardSpecs.guard);
export const VAULT_ERRORS = table(guardSpecs.vault);
export const PASSPORT_ERRORS = table(guardSpecs.passport);
export const MODULE_ERRORS = table(guardSpecs.modules);
export const OUTCOME_ERRORS = table(guardSpecs.outcome);
/** Error codes of OpenZeppelin's account that a wallet can run into. */
export const WALLET_ERRORS = table(guardSpecs.wallet);

/** Contracts use the same small numbers, so a name depends on who said it. */
export const namesOf = (table: Map<string, Map<number, string>>): ErrorNames => (code, at) => {
  if (at !== undefined) return table.get(at)?.get(code);
  return [...table.values()].map((t) => t.get(code)).find((n) => n !== undefined);
};

/** Asks a contract something. Costs nothing and needs no key. */
export async function ask<T>(qs: QuantaSwitch, spec: contract.Spec, id: string, fn: string, args: object, names: ErrorNames): Promise<T> {
  const v = await qs.read(id, fn, spec.funcArgsToScVals(fn, args), names);
  return unwrap(spec.funcResToNative(fn, v)) as T;
}

/** `Option<T>` arrives as null or undefined. */
export const maybe = <T>(v: T | null | undefined): T | undefined => v ?? undefined;

