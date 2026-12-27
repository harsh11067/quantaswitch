//! An OpenZeppelin smart account, in OpenZeppelin's own compiled code, with the
//! guard on its only rule.

use crate::{sha256, to_vec, CallResult, Ed, Pq, World};
use asset_passport::{AssetPassport, AssetPassportClient, Opinion};
use mldsa_verifier::{MlDsaVerifier, OZ_CONTEXT};
use module_registry::{ModuleRegistry, ModuleRegistryClient};
use oz_types::{ContextRuleType, Signer};
use quanta_guard::{
    Call, Cap, Install, Mandate, Modules, Perimeter, QuantaGuard, QuantaGuardClient, Witness,
};
use soroban_sdk::{
    contracttype,
    testutils::{Address as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    vec,
    xdr::{self, SorobanAuthorizationEntry, SorobanAuthorizedInvocation, ToXdr},
    Address, Bytes, BytesN, Env, IntoVal, Map, String, Symbol, Val, Vec,
};
use std::vec::Vec as StdVec;
use witness_verifier::{WitnessVerifier, CONTEXT as WITNESS_CONTEXT};

pub const OZ_ACCOUNT: &[u8] = include_bytes!("../fixtures/oz_wallet.wasm");
pub const OZ_ED25519: &[u8] = include_bytes!("../fixtures/oz_ed25519_verifier.wasm");
pub const DAY: u64 = 86_400;
pub const FUNDS: i128 = 10_000;
pub const BUDGET: i128 = 100;

// These two mirror `stellar_accounts::smart_account`.
#[contracttype]
pub struct AuthPayload {
    pub context_rule_ids: Vec<u32>,
    pub signers: Map<Signer, Bytes>,
}
#[contracttype]
pub struct AuthDigestPreimage {
    pub account: Address,
    pub context_rule_ids: Vec<u32>,
    pub signature_payload: BytesN<32>,
}

/// Who signs a request to the account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Ed,
    Pq,
    /// The witness, saying it has seen these flags.
    Witness(u32),
    /// The agent on the mandate's rule.
    Agent,
}

pub struct Guarded {
    pub w: World,
    pub acct: Address,
    pub guard: Address,
    pub ed: Signer,
    pub pq: Signer,
    pub witness: Signer,
    pub witness_key: Pq,
    pub agent: Signer,
    pub agent_key: Ed,
    /// Paid before.
    pub alice: Address,
    pub thief: Address,
    pub haven: Address,
    /// A guardian is an ordinary account here: `quanta-account` with one key.
    pub guardian: (Address, Ed),
    pub passport: Address,
    pub registry: Address,
    pub auditor: Address,
    pub attesters: StdVec<Address>,
}

impl Guarded {
    pub fn plain() -> Self {
        Self::new(|_, _| {})
    }

    pub fn new(change: impl FnOnce(&Guarded, &mut Perimeter)) -> Self {
        Self::with(OzCode::Native, change)
    }

    /// Runs every contract as compiled, for realistic metering.
    pub fn from_wasm(change: impl FnOnce(&Guarded, &mut Perimeter)) -> Self {
        Self::with(OzCode::Wasm, change)
    }

    fn with(code: OzCode, change: impl FnOnce(&Guarded, &mut Perimeter)) -> Self {
        let mut w = match code {
            OzCode::Native => World::new(),
            OzCode::Wasm => World::from_wasm(),
        };
        let env = w.env.clone();
        env.ledger().with_mut(|l| {
            l.timestamp = 1_800_000_000;
            l.max_entry_ttl = 20_000_000;
        });
        let native = matches!(code, OzCode::Native);
        macro_rules! put {
            ($c:expr, $f:literal, $args:expr) => {
                if native {
                    env.register($c, $args)
                } else {
                    env.register(crate::wasm($f).as_slice(), $args)
                }
            };
        }
        let mldsa = put!(MlDsaVerifier, "mldsa_verifier", ());
        let wv = put!(WitnessVerifier, "witness_verifier", ());
        let guard = put!(QuantaGuard, "quanta_guard", ());
        let registry = put!(ModuleRegistry, "module_registry", ());
        let attesters: StdVec<Address> = (0..3).map(|_| Address::generate(&env)).collect();
        let list = Vec::from_iter(&env, attesters.iter().cloned());
        let passport = put!(AssetPassport, "asset_passport", (list, 2u32, 100u64));
        let witness_key = Pq::new(77);
        let agent_key = Ed::new(55);
        let hash = |k: &Pq| -> Bytes { k.key_ref(&env).pk_hash.into() };
        let edv = env.register(OZ_ED25519, ());
        let mut g = Guarded {
            acct: w.acct.clone(),
            guard,
            ed: Signer::External(edv.clone(), w.ed.pk(&env).into()),
            pq: Signer::External(mldsa, hash(&w.pq)),
            witness: Signer::External(wv, hash(&witness_key)),
            witness_key,
            agent: Signer::External(edv, agent_key.pk(&env).into()),
            agent_key,
            alice: Address::generate(&env),
            thief: Address::generate(&env),
            haven: Address::generate(&env),
            guardian: w.guardians.remove(0),
            passport,
            registry,
            auditor: Address::generate(&env),
            attesters,
            w,
        };
        let mut p = g.perimeter();
        change(&g, &mut p);
        let install = Install {
            threshold: 1,
            perimeter: vec![&env, p],
            mandate: vec![&env],
        };
        let mut policies = Map::<Address, Val>::new(&env);
        policies.set(g.guard.clone(), install.into_val(&env));
        let signers = vec![&env, g.ed.clone(), g.pq.clone(), g.witness.clone()];
        g.acct = env.register(OZ_ACCOUNT, (signers, policies));
        for t in [&g.w.token, &g.w.other_token] {
            StellarAssetClient::new(&env, t)
                .mock_all_auths()
                .mint(&g.acct, &FUNDS);
        }
        env.set_auths(&[]);
        g
    }

    pub fn perimeter(&self) -> Perimeter {
        let env = &self.w.env;
        Perimeter {
            budgets: vec![
                env,
                Cap {
                    token: self.w.token.clone(),
                    per_day: BUDGET,
                },
            ],
            haven: Some(self.haven.clone()),
            known: vec![env, self.alice.clone()],
            callable: vec![env],
            known_only: true,
            passport: None,
            verified_only: false,
            trip_percent: 0,
            trip_count: 0,
            witness: vec![env],
            modules: vec![env],
            guardians: vec![env, self.guardian.0.clone()],
            pay_days: 1,
            control_days: 7,
            day_secs: DAY,
        }
    }

    pub fn watched_by(&self, flags: u32) -> Vec<Witness> {
        let Signer::External(verifier, _) = self.witness.clone() else {
            unreachable!()
        };
        let key = self.witness_key.key_ref(&self.w.env).pk_hash;
        vec![
            &self.w.env,
            Witness {
                verifier,
                key,
                flags,
            },
        ]
    }

    pub fn vetted(&self) -> Vec<Modules> {
        let env = &self.w.env;
        vec![
            env,
            Modules {
                registry: self.registry.clone(),
                auditors: vec![env, self.auditor.clone()],
                min: 1,
            },
        ]
    }

    pub fn env(&self) -> &Env {
        &self.w.env
    }
    pub fn client(&self) -> QuantaGuardClient<'_> {
        QuantaGuardClient::new(&self.w.env, &self.guard)
    }
    pub fn passport(&self) -> AssetPassportClient<'_> {
        AssetPassportClient::new(&self.w.env, &self.passport)
    }
    pub fn registry(&self) -> ModuleRegistryClient<'_> {
        ModuleRegistryClient::new(&self.w.env, &self.registry)
    }
    pub fn holds(&self, who: &Address) -> i128 {
        TokenClient::new(&self.w.env, &self.w.token).balance(who)
    }

    /// Time passes: a ledger every five seconds.
    pub fn wait(&self, secs: u64) {
        self.w.env.ledger().with_mut(|l| {
            l.timestamp += secs;
            l.sequence_number += (secs / 5) as u32;
        });
    }

    pub fn signature(&self, payload: &[u8; 32], rules: &[u32], keys: &[Key]) -> Val {
        let env = &self.w.env;
        let rules = Vec::from_iter(env, rules.iter().copied());
        let digest = AuthDigestPreimage {
            account: self.acct.clone(),
            context_rule_ids: rules.clone(),
            signature_payload: BytesN::from_array(env, payload),
        };
        let digest = sha256(&[&to_vec(&digest.to_xdr(env))]);
        let mut signers = Map::new(env);
        for k in keys {
            let (signer, sig): (&Signer, Bytes) = match k {
                Key::Ed => (&self.ed, self.w.ed.sign(env, &digest).into()),
                Key::Agent => (&self.agent, self.agent_key.sign(env, &digest).into()),
                Key::Pq => {
                    let sig = self.w.pq.raw_sign(&digest, OZ_CONTEXT);
                    let both = [self.w.pq.pk.clone(), sig].concat();
                    (&self.pq, Bytes::from_slice(env, &both))
                }
                Key::Witness(flags) => {
                    let sig = witness_signature(&self.witness_key, &digest, *flags);
                    (&self.witness, Bytes::from_slice(env, &sig))
                }
            };
            signers.set(signer.clone(), sig);
        }
        AuthPayload {
            context_rule_ids: rules,
            signers,
        }
        .into_val(env)
    }

    /// The first contract error of the last call. A refusal inside
    /// `__check_auth` reaches the caller only as a trap, so read the host's log.
    fn last_error(&self) -> Option<u32> {
        let log = self.w.env.host().get_diagnostic_events().unwrap().0;
        log.iter().find_map(|e| {
            let xdr::ContractEventBody::V0(b) = &e.event.body;
            b.topics.iter().find_map(|t| match t {
                xdr::ScVal::Error(xdr::ScError::Contract(n)) => Some(*n),
                _ => None,
            })
        })
    }
    /// Runs `f`, which has to be refused, and says why it was.
    pub fn why(&self, f: impl FnOnce() -> CallResult) -> u32 {
        assert!(f().is_err(), "should have been refused");
        self.last_error().unwrap_or(0)
    }

    /// One signed entry for a tree of calls, all under rule `rule`.
    pub fn sign_tree(
        &self,
        tree: SorobanAuthorizedInvocation,
        rule: u32,
        keys: &[Key],
    ) -> SorobanAuthorizationEntry {
        fn size(i: &SorobanAuthorizedInvocation) -> usize {
            1 + i.sub_invocations.iter().map(size).sum::<usize>()
        }
        let rules = std::vec![rule; size(&tree)];
        self.w
            .entry_for(&self.acct, tree, |p| self.signature(p, &rules, keys))
    }

    /// Calls `contract.func(args)`, authorized by the account.
    pub fn call(
        &self,
        rule: u32,
        keys: &[Key],
        contract: &Address,
        func: &str,
        args: Vec<Val>,
        more: &[SorobanAuthorizationEntry],
    ) -> CallResult {
        let tree = self.w.invocation(contract, func, &args, std::vec![]);
        let mut entries = std::vec![self.sign_tree(tree, rule, keys)];
        entries.extend_from_slice(more);
        self.w.submit(&entries, contract, func, args)
    }

    pub fn pay(&self, keys: &[Key], to: &Address, amount: i128) -> CallResult {
        self.pay_token(0, keys, &self.w.token, to, amount)
    }
    pub fn pay_token(
        &self,
        rule: u32,
        keys: &[Key],
        token: &Address,
        to: &Address,
        amount: i128,
    ) -> CallResult {
        let args = (self.acct.clone(), to.clone(), amount).into_val(&self.w.env);
        self.call(rule, keys, token, "transfer", args, &[])
    }

    /// `account.execute(target, func, args)`
    pub fn execute(
        &self,
        keys: &[Key],
        target: &Address,
        func: &str,
        args: Vec<Val>,
        more: &[SorobanAuthorizationEntry],
    ) -> CallResult {
        let env = &self.w.env;
        let args = (target.clone(), Symbol::new(env, func), args).into_val(env);
        self.call(0, keys, &self.acct, "execute", args, more)
    }
    /// A function of the guard, called through the account.
    pub fn guard_fn(&self, keys: &[Key], func: &str, args: Vec<Val>) -> CallResult {
        self.execute(keys, &self.guard, func, args, &[])
    }

    pub fn call_of(&self, contract: &Address, func: &str, args: Vec<Val>) -> Call {
        Call {
            contract: contract.clone(),
            func: Symbol::new(&self.w.env, func),
            args,
        }
    }
    pub fn payment(&self, to: &Address, amount: i128) -> Call {
        let args = (self.acct.clone(), to.clone(), amount).into_val(&self.w.env);
        self.call_of(&self.w.token, "transfer", args)
    }
    pub fn announce(&self, keys: &[Key], call: &Call) -> CallResult {
        let args = (self.acct.clone(), call.clone(), None::<Address>).into_val(&self.w.env);
        self.guard_fn(keys, "announce", args)
    }
    /// With a guardian who stands behind it from the start.
    pub fn announce_backed(&self, keys: &[Key], call: &Call) -> CallResult {
        let env = &self.w.env;
        let by = &self.guardian.0;
        let args: Vec<Val> = (self.acct.clone(), call.clone(), Some(by.clone())).into_val(env);
        let more = self.guardian_signs(&self.guard, "announce", &args);
        self.execute(keys, &self.guard, "announce", args, &[more])
    }
    pub fn guardian_signs(
        &self,
        contract: &Address,
        func: &str,
        args: &Vec<Val>,
    ) -> SorobanAuthorizationEntry {
        let (who, key) = &self.guardian;
        self.w.entry(who, crate::By::C(key), contract, func, args)
    }
    /// A guardian calls the guard directly.
    pub fn as_guardian(&self, func: &str, args: Vec<Val>) -> CallResult {
        let e = self.guardian_signs(&self.guard, func, &args);
        self.w.submit(&[e], &self.guard, func, args)
    }

    /// The account changes itself, for example with `add_signer`.
    pub fn own(&self, keys: &[Key], func: &str, args: Vec<Val>) -> CallResult {
        self.call(0, keys, &self.acct, func, args, &[])
    }

    /// As if the account had called this function before, in public. That it
    /// really gets there that way is tested by itself.
    pub fn familiar(&self, contract: &Address, func: &str) {
        let env = &self.w.env;
        let f = call_names::function(env, contract, &Symbol::new(env, func));
        let code = call_names::code(env, contract).unwrap();
        env.as_contract(&self.guard, || {
            env.storage()
                .persistent()
                .set(&quanta_guard::Key::Used(self.acct.clone(), f), &code)
        });
    }

    /// As if it had named these before.
    pub fn names(&self, all: &[Val]) {
        let env = &self.w.env;
        let marks: StdVec<_> = all.iter().map(|v| call_names::mark(env, v)).collect();
        env.as_contract(&self.guard, || {
            for m in marks {
                let key = quanta_guard::Key::Named(self.acct.clone(), m);
                env.storage().persistent().set(&key, &());
            }
        });
    }

    /// What opens the trap of `mandate()`.
    pub fn secret_tag(&self, secret: &[u8]) -> BytesN<32> {
        let xdr = to_vec(&self.acct.clone().to_xdr(&self.w.env));
        BytesN::from_array(&self.w.env, &sha256(&[b"QSTW", &xdr, secret]))
    }

    pub fn mandate(&self) -> Mandate {
        let env = &self.w.env;
        Mandate {
            token: self.w.token.clone(),
            per_call: 5,
            per_day: 20,
            payees: vec![env, self.alice.clone()],
            functions: vec![env],
            until: env.ledger().timestamp() + 90 * DAY,
            purpose: BytesN::from_array(env, &[1; 32]),
            tag: self.secret_tag(b"secret"),
        }
    }
    pub fn rule_args(&self, signers: Vec<Signer>, install: Install) -> Vec<Val> {
        let env = &self.w.env;
        let mut policies = Map::<Address, Val>::new(env);
        policies.set(self.guard.clone(), install.into_val(env));
        (
            ContextRuleType::Default,
            String::from_str(env, "agent"),
            None::<u32>,
            signers,
            policies,
        )
            .into_val(env)
    }
    /// Gives the agent a mandate, the slow way. It becomes rule 1.
    pub fn hire(&self, keys: &[Key], m: Mandate) {
        let env = &self.w.env;
        let install = Install {
            threshold: 1,
            perimeter: vec![env],
            mandate: vec![env, m],
        };
        let args = self.rule_args(vec![env, self.agent.clone()], install);
        let call = self.call_of(&self.acct, "add_context_rule", args.clone());
        self.announce(keys, &call).unwrap();
        self.wait(7 * DAY);
        self.own(keys, "add_context_rule", args).unwrap();
    }

    /// Verifies an asset with all attesters. `code` and `issuer` as in XDR.
    pub fn vouch(&self, asset: &Bytes, opinion: Opinion, how_many: usize) -> Address {
        self.vote(asset, opinion, "example.org", 0..how_many)
    }
    pub fn vote(
        &self,
        asset: &Bytes,
        opinion: Opinion,
        domain: &str,
        who: std::ops::Range<usize>,
    ) -> Address {
        let env = &self.w.env;
        let domain = String::from_str(env, domain);
        let evidence = BytesN::from_array(env, &[7; 32]);
        let mut token = None;
        for a in &self.attesters[who] {
            env.mock_all_auths();
            token = Some(
                self.passport()
                    .attest(a, asset, &domain, &opinion, &evidence),
            );
        }
        env.set_auths(&[]);
        token.unwrap()
    }
}

enum OzCode {
    Native,
    Wasm,
}

/// `be32(flags) ‖ public key ‖ signature`
pub fn witness_signature(k: &Pq, digest: &[u8; 32], flags: u32) -> StdVec<u8> {
    let be = flags.to_be_bytes();
    let msg = sha256(&[b"QS4W", digest, &be]);
    [be.to_vec(), k.pk.clone(), k.raw_sign(&msg, WITNESS_CONTEXT)].concat()
}

/// XDR of a classic asset.
pub fn asset(env: &Env, code: &str, issuer: &[u8; 32]) -> Bytes {
    let size = if code.len() <= 4 { 4 } else { 12 };
    let mut raw = std::vec![0, 0, 0, if size == 4 { 1 } else { 2 }];
    raw.extend_from_slice(code.as_bytes());
    raw.resize(4 + size, 0);
    raw.extend_from_slice(&[0; 4]);
    raw.extend_from_slice(issuer);
    Bytes::from_slice(env, &raw)
}

/// Deploys the asset contract of a classic asset.
pub fn sac(env: &Env, asset: &Bytes) -> Address {
    env.deployer().with_stellar_asset(asset.clone()).deploy()
}
