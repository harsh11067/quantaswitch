/** How the contracts remember whom a call has named, and which function was used. */
import { sha256 } from "@noble/hashes/sha2.js";
import { Address, xdr } from "@stellar/stellar-sdk";
import { concat, utf8 } from "./bytes.ts";

const addr = (a: string) => Address.fromString(a).toScVal();

/** `sha256(xdr(value))` */
export const nameMark = (who: string | xdr.ScVal): Uint8Array => sha256((typeof who === "string" ? addr(who) : who).toXdr());

/** `sha256("QSFN" ‖ xdr(contract) ‖ xdr(function))` */
export const functionMark = (contract: string, func: string): Uint8Array => sha256(concat(utf8("QSFN"), addr(contract).toXdr(), xdr.ScVal.scvSymbol(func).toXdr()));
