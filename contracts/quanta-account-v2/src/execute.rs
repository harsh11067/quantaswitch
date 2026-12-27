//! Signing outcomes instead of calls.
//!
//! A wallet shows a prediction of what a transaction will do and then asks for
//! a signature on the transaction. Attackers live in that gap: a contract can
//! tell a simulation from the real thing, a server can lie about what it
//! simulated. Here the owner signs what may leave and what must arrive, and the
//! account compares its real balances before and after. If they don't fit,
//! nothing has happened.
//!
//! Three rules of Soroban make that sound: a contract can move this account's
//! tokens only with an authorization for that very transfer; it can't call back
//! into this account; and a failed call undoes everything.

use crate::{
    budget::{self, Charge},
    events, freeze, mandate, queue, shield,
    state::{self, Bound, Config, Grant, Plan, QueueKind, Queued},
    QuantaError, MAX_BUDGETS, MAX_QUEUE,
};
use call_names::Names;
use quanta_shared_v2::{Tier, When};
use soroban_sdk::{
    auth::{ContractContext, InvokerContractAuthEntry, SubContractInvocation},
    symbol_short,
    token::TokenClient,
    Address, Env, Symbol, TryFromVal, Val, Vec,
};

pub const MAX_CALLS: u32 = 8;
pub const MAX_BOUNDS: u32 = 8;
/// Grants of one plan, all levels together.
const MAX_GRANTS: u32 = 16;

/// The most things that are weighed because the account once got them.
const MAX_HOLDINGS: u32 = 12;

/// Everybody and everything that a plan deals with.
pub struct Touched {
    /// Contracts it calls or authorizes, and whom it pays.
    pub who: Vec<Address>,
    /// Whom and what the arguments name. A contract may pay what it holds for
    /// us to any of them.
    named: Names,
    /// Every function it calls, or authorizes others to call.
    uses: Vec<Grant>,
    /// Some of it can't be read.
    opaque: bool,
}

impl Touched {
    pub fn new(env: &Env) -> Self {
        Touched {
            who: Vec::new(env),
            named: Names::new(env),
            uses: Vec::new(env),
            opaque: false,
        }
    }

    fn note(&mut self, a: Address) {
        if !self.who.contains(&a) {
            self.who.push_back(a);
        }
    }

    fn call(&mut self, env: &Env, g: Grant) {
        self.note(g.contract.clone());
        self.opaque |= !self.named.read(env, &g.args);
        self.uses.push_back(g);
    }

    /// Is everybody in it somebody that `ok` says yes to? The account itself
    /// and its tokens with a budget always are.
    fn only(&self, env: &Env, ok: impl Fn(&Address) -> bool) -> bool {
        let me = env.current_contract_address();
        let budgets = state::budgets(env);
        !self.opaque
            && self
                .who
                .iter()
                .chain(self.named.who.iter())
                .all(|a| a == me || budgets.iter().any(|b| b.token == a) || ok(&a))
    }

    /// Named by the owner in advance, all of them.
    pub fn all_trusted(&self, env: &Env, cfg: &Config) -> bool {
        self.named.marks.is_empty() && self.only(env, |a| shield::trusted(cfg, a))
    }

    fn marks_known(&self, env: &Env) -> bool {
        self.named.marks.iter().all(|m| state::named(env, &m))
    }

    /// May the owner do this without a wait?
    fn known(&self, env: &Env, cfg: &Config) -> Result<(), QuantaError> {
        let ok = |a: &Address| {
            shield::knows(env, cfg, a) || state::named(env, &call_names::mark(env, &a.to_val()))
        };
        // Whom it calls and pays has to be known as that.
        if !self.who.iter().all(|a| shield::knows(env, cfg, &a))
            || !self.only(env, ok)
            || !self.marks_known(env)
        {
            return Err(QuantaError::NewDestination);
        }
        let again = |g: Grant| shield::familiar(env, &g.contract, &g.func);
        if !self.uses.iter().all(again) {
            return Err(QuantaError::FirstUse);
        }
        Ok(())
    }

    /// May the key of this mandate? Its payments were checked before.
    fn within(&self, env: &Env, cfg: &Config, id: u32) -> Result<(), QuantaError> {
        let m = state::mandate(env, id).ok_or(QuantaError::SessionNotFound)?;
        let allowed = |g: Grant| mandate::allows(env, id, &m, &g.contract, &g.func);
        if !self.only(env, |a| mandate::names(env, cfg, &m, a))
            || !self.marks_known(env)
            || !self.uses.iter().all(allowed)
        {
            return Err(QuantaError::MandateExceeded);
        }
        Ok(())
    }

    /// It has waited in public, and nobody has called it off.
    pub fn learn(&self, env: &Env, cfg: &Config) {
        self.who.iter().for_each(|a| shield::learn(env, cfg, &a));
        for a in self.named.who.iter() {
            shield::learn_name(env, &call_names::mark(env, &a.to_val()));
        }
        self.named
            .marks
            .iter()
            .for_each(|m| shield::learn_name(env, &m));
        self.uses
            .iter()
            .for_each(|g| shield::learn_use(env, &g.contract, &g.func));
    }
}

/// Runs a plan now. What leaves counts against the instant budget.
pub fn now(env: &Env, cfg: &Config, plan: &Plan) -> Result<Vec<Bound>, QuantaError> {
    freeze::ensure_open(env, cfg)?;
    let agent = state::take_acting(env, plan);
    let touched = check(env, plan)?;
    // Whoever talked the guardians into a new key may not reach anybody new
    // through a contract that pays where it is told either.
    if state::probation(env).is_some() && !touched.all_trusted(env, cfg) {
        return Err(QuantaError::OnProbation);
    }
    match agent {
        Some(id) => touched.within(env, cfg, id)?,
        None if shield::known_only(env) => touched.known(env, cfg)?,
        None => {}
    }
    let changes = run(env, plan, &touched)?;
    // Loaded only now: a payment signed for separately may have happened since.
    let mut list = state::budgets(env);
    for c in changes.iter().filter(|c| c.min_change < 0) {
        let out = c.min_change.saturating_neg();
        match budget::charge(env, cfg, &mut list, &c.asset, out) {
            Charge::Ok { .. } => {}
            _ => return Err(QuantaError::UseQueue),
        }
    }
    state::set_budgets(env, &list);
    shield::watch(env, cfg, &list, 1)?;
    Ok(changes)
}

/// Files a plan in the queue: for more than the instant budget, or for the
/// first contact with a contract.
pub fn file(env: &Env, cfg: &mut Config, plan: Plan) -> Result<u64, QuantaError> {
    freeze::ensure_open(env, cfg)?;
    let touched = check(env, &plan)?;
    if state::probation(env).is_some() {
        return Err(QuantaError::OnProbation);
    }
    let mut q = state::queue(env);
    if q.len() >= MAX_QUEUE {
        return Err(QuantaError::QueueFull);
    }
    // One unknown address makes the whole plan unknown.
    let first = plan.calls.get_unchecked(0).contract;
    let judged = touched
        .who
        .iter()
        .find(|a| !shield::knows(env, cfg, a))
        .or_else(|| touched.who.iter().find(|a| !shield::trusted(cfg, a)))
        .unwrap_or(first.clone());
    let mut secs = queue::least_delay(env, cfg, &judged);
    // The same day in public for a new name in the arguments, and for a function
    // that nobody has seen this account use.
    if shield::known_only(env) && touched.known(env, cfg).is_err() {
        secs = secs.max(cfg.days(1));
    }
    let (mut token, mut amount) = (first.clone(), 0);
    for b in plan.bounds.iter().filter(|b| b.min_change < 0) {
        let out = b.min_change.saturating_neg();
        let waiting = queue::waiting(env, &q, &b.asset).saturating_add(out);
        secs = secs.max(queue::delay(env, cfg, &b.asset, &judged, waiting));
        if out > amount {
            (token, amount) = (b.asset, out);
        }
    }
    let item = Queued {
        id: cfg.take_id(),
        token,
        to: first,
        amount,
        kind: QueueKind::Execute,
        tier: Tier::Owner,
        confirmed: false,
        ready: When::after(env, secs),
        expires: When::after(env, secs + cfg.days(queue::OPEN_DAYS)),
    };
    state::set_plan(env, item.id, &plan);
    let id = item.id;
    queue::announce(env, &item);
    q.push_back(item);
    state::set_queue(env, &q);
    Ok(id)
}

/// Makes the calls and holds the account to its bounds.
///
/// Not only what the plan mentions is weighed, and what has a budget. A share in
/// a pool is worth something too. So every contract that gets our authority is
/// asked what we have there, and so is everything a plan once brought in.
pub fn run(env: &Env, plan: &Plan, touched: &Touched) -> Result<Vec<Bound>, QuantaError> {
    let me = env.current_contract_address();
    let mut before = Vec::new(env);
    let mut asked = assets(env, &plan.bounds);
    for asset in asked.iter() {
        let min_change = TokenClient::new(env, &asset).balance(&me);
        before.push_back(Bound { asset, min_change });
    }
    let held = state::holdings(env);
    let more = held
        .iter()
        .chain(touched.uses.iter().map(|g| g.contract))
        .chain(touched.named.who.iter());
    for asset in more {
        if asset == me || asked.contains(&asset) || call_names::code(env, &asset).is_none() {
            continue;
        }
        asked.push_back(asset.clone());
        if let Ok(Ok(min_change)) = TokenClient::new(env, &asset).try_balance(&me) {
            before.push_back(Bound { asset, min_change });
        }
    }
    for c in plan.calls.iter() {
        if !c.grants.is_empty() {
            env.authorize_as_current_contract(entries(env, &c.grants));
        }
        env.invoke_contract::<Val>(&c.contract, &c.func, c.args);
    }
    let mut changes = Vec::new(env);
    // What was there first stays on the list, so nobody can push it out.
    let mut keep = Vec::new(env);
    let mut got = Vec::new(env);
    let budgets = state::budgets(env);
    for b in before.iter() {
        let now = TokenClient::new(env, &b.asset).balance(&me);
        // Tokens with a budget are weighed anyway.
        if now > 0 && !budgets.iter().any(|x| x.token == b.asset) {
            let list = if held.contains(&b.asset) {
                &mut keep
            } else {
                &mut got
            };
            list.push_back(b.asset.clone());
        }
        // Both are balances of ours. A token that lies about them can only
        // cheat about itself.
        let change = now.saturating_sub(b.min_change);
        let least = plan
            .bounds
            .iter()
            .find(|x| x.asset == b.asset)
            .map_or(0, |x| x.min_change);
        if change < least {
            return Err(QuantaError::EffectBound);
        }
        if change != 0 {
            changes.push_back(Bound {
                asset: b.asset,
                min_change: change,
            });
        }
    }
    for a in got.iter() {
        if keep.len() < MAX_HOLDINGS {
            keep.push_back(a);
        }
    }
    if keep != held {
        state::set_holdings(env, &keep);
    }
    events::Executed {
        changes: changes.clone(),
    }
    .publish(env);
    Ok(changes)
}

/// Everything that is weighed: what the plan names, and every token with a
/// budget, which may not shrink unless the plan says so.
fn assets(env: &Env, bounds: &Vec<Bound>) -> Vec<Address> {
    let mut out = Vec::new(env);
    bounds.iter().for_each(|b| out.push_back(b.asset));
    for b in state::budgets(env).iter() {
        if !out.contains(&b.token) {
            out.push_back(b.token);
        }
    }
    out
}

/// Refuses plans that could take something no balance shows. Returns every
/// address the plan deals with.
pub fn check(env: &Env, plan: &Plan) -> Result<Touched, QuantaError> {
    let n = plan.calls.len();
    if n == 0 || n > MAX_CALLS || plan.bounds.len() > MAX_BOUNDS {
        return Err(QuantaError::InvalidConfig);
    }
    let weighed = assets(env, &plan.bounds);
    if weighed.len() > MAX_BOUNDS + MAX_BUDGETS || twice(&plan.bounds) {
        return Err(QuantaError::InvalidConfig);
    }
    let me = env.current_contract_address();
    let mut touched = Touched::new(env);
    // They come from whoever wrote the plan, so they prove nothing.
    plan.bounds.iter().for_each(|b| touched.named.add(b.asset));
    let mut left = MAX_GRANTS;
    for c in plan.calls.iter() {
        // As the direct caller this account needs no further authorization, so
        // moving money this way would leave no trace in the grants.
        if c.contract == me || gives_away(env, &c.func) || moves(&c.func) {
            return Err(QuantaError::CallDenied);
        }
        touched.call(
            env,
            Grant {
                contract: c.contract,
                func: c.func,
                args: c.args,
                grants: Vec::new(env),
            },
        );
        grants(env, &me, &c.grants, &weighed, &mut touched, &mut left)?;
    }
    Ok(touched)
}

fn grants(
    env: &Env,
    me: &Address,
    list: &Vec<Grant>,
    weighed: &Vec<Address>,
    touched: &mut Touched,
    left: &mut u32,
) -> Result<(), QuantaError> {
    for g in list.iter() {
        *left = left.checked_sub(1).ok_or(QuantaError::InvalidConfig)?;
        if g.contract == *me || gives_away(env, &g.func) {
            return Err(QuantaError::CallDenied);
        }
        if moves(&g.func) {
            let who = |i| {
                let v: Option<Val> = g.args.get(i);
                v.and_then(|v| Address::try_from_val(env, &v).ok())
            };
            // Only our own money, and only money that is weighed afterwards.
            if who(0).as_ref() != Some(me) || !weighed.contains(&g.contract) {
                return Err(QuantaError::CallDenied);
            }
            if g.func == symbol_short!("transfer") {
                touched.note(who(1).ok_or(QuantaError::CallDenied)?);
            }
        } else {
            touched.call(env, g.clone());
        }
        grants(env, me, &g.grants, weighed, touched, left)?;
    }
    Ok(())
}

fn twice(bounds: &Vec<Bound>) -> bool {
    bounds
        .iter()
        .enumerate()
        .any(|(i, b)| bounds.iter().take(i).any(|o| o.asset == b.asset))
}

fn moves(f: &Symbol) -> bool {
    *f == symbol_short!("transfer") || *f == symbol_short!("burn")
}

/// Rights over money or over a token. They outlast the call, and no balance
/// shows them.
fn gives_away(env: &Env, f: &Symbol) -> bool {
    *f == symbol_short!("approve")
        || *f == symbol_short!("set_admin")
        || *f == Symbol::new(env, "increase_allowance")
}

fn entries(env: &Env, list: &Vec<Grant>) -> Vec<InvokerContractAuthEntry> {
    let mut out = Vec::new(env);
    for g in list.iter() {
        out.push_back(InvokerContractAuthEntry::Contract(SubContractInvocation {
            sub_invocations: entries(env, &g.grants),
            context: ContractContext {
                contract: g.contract,
                fn_name: g.func,
                args: g.args,
            },
        }));
    }
    out
}
