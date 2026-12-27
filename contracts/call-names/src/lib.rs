#![no_std]
#![forbid(unsafe_code)]
//! What does a call name, and has this very function been used before?
//!
//! A contract can hold money for an account in its own books, and pay it out to
//! whoever its arguments name. No balance of the account shows that. So whoever
//! is named in a call counts as somebody the call deals with, wherever the name
//! stands and whatever the function is called.
//!
//! There is no list of dangerous functions here, because nobody can finish one.
//! It is the other way round: what is new waits in public, and what has been
//! done before, by the same code, doesn't.

use soroban_sdk::{
    xdr::ToXdr, Address, Bytes, BytesN, Duration, Env, Executable, Map, MuxedAddress, String,
    Symbol, Timepoint, TryFromVal, Val, Vec,
};

/// Lists and maps are read this deep.
pub const MAX_DEPTH: u32 = 3;
/// More names than this in one list of arguments can't be looked at.
pub const MAX_NAMES: u32 = 24;
/// The XDR of a symbol of 24 characters: kind, length and text.
const SHORT_SYMBOL: u32 = 32;

/// Everything in some arguments that can stand for somebody.
#[derive(Clone)]
pub struct Names {
    /// Plain addresses.
    pub who: Vec<Address>,
    /// Hashes of everything else with room for an address of some chain: an
    /// address with a number behind it, bytes, text, and 256-bit numbers.
    pub marks: Vec<BytesN<32>>,
}

impl Names {
    pub fn new(env: &Env) -> Self {
        Names {
            who: Vec::new(env),
            marks: Vec::new(env),
        }
    }

    /// Adds what `args` names. `false` if that can't be said for sure: too much
    /// of it, too deep, or of a kind that isn't known here.
    pub fn read(&mut self, env: &Env, args: &Vec<Val>) -> bool {
        self.walk(env, args, MAX_DEPTH)
    }

    fn walk(&mut self, env: &Env, args: &Vec<Val>, depth: u32) -> bool {
        args.iter().all(|v| {
            if let Ok(a) = Address::try_from_val(env, &v) {
                self.add(a);
            } else if let Ok(l) = Vec::<Val>::try_from_val(env, &v) {
                return depth > 0 && self.walk(env, &l, depth - 1);
            } else if let Ok(m) = Map::<Val, Val>::try_from_val(env, &v) {
                return depth > 0
                    && self.walk(env, &m.keys(), depth - 1)
                    && self.walk(env, &m.values(), depth - 1);
            } else if !small(env, &v) {
                if !text(env, &v) {
                    return false;
                }
                // Who is behind the number counts too, and by itself.
                if let Ok(m) = MuxedAddress::try_from_val(env, &v) {
                    self.add(m.address());
                }
                let m = mark(env, &v);
                if !self.marks.contains(&m) {
                    self.marks.push_back(m);
                }
            }
            self.who.len() + self.marks.len() <= MAX_NAMES
        })
    }

    pub fn add(&mut self, a: Address) {
        if !self.who.contains(&a) {
            self.who.push_back(a);
        }
    }
}

/// No address of any chain fits in here. The shortest are Bitcoin's old ones,
/// with 26 characters, so longer symbols count as names.
fn small(env: &Env, v: &Val) -> bool {
    v.is_void()
        || bool::try_from_val(env, v).is_ok()
        || u32::try_from_val(env, v).is_ok()
        || i32::try_from_val(env, v).is_ok()
        || (Symbol::try_from_val(env, v).is_ok() && v.to_xdr(env).len() <= SHORT_SYMBOL)
        || u64::try_from_val(env, v).is_ok()
        || i64::try_from_val(env, v).is_ok()
        || i128::try_from_val(env, v).is_ok()
        || u128::try_from_val(env, v).is_ok()
        || Timepoint::try_from_val(env, v).is_ok()
        || Duration::try_from_val(env, v).is_ok()
        || Bytes::try_from_val(env, v).is_ok_and(|b| b.is_empty())
        || String::try_from_val(env, v).is_ok_and(|s| s.is_empty())
}

fn text(env: &Env, v: &Val) -> bool {
    Symbol::try_from_val(env, v).is_ok()
        || Bytes::try_from_val(env, v).is_ok()
        || String::try_from_val(env, v).is_ok()
        || MuxedAddress::try_from_val(env, v).is_ok()
        || soroban_sdk::U256::try_from_val(env, v).is_ok()
        || soroban_sdk::I256::try_from_val(env, v).is_ok()
}

/// `sha256(xdr(value))`
pub fn mark(env: &Env, v: &Val) -> BytesN<32> {
    env.crypto().sha256(&v.to_xdr(env)).to_bytes()
}

/// `sha256("QSFN" ‖ xdr(contract) ‖ xdr(function))`
pub fn function(env: &Env, contract: &Address, func: &Symbol) -> BytesN<32> {
    let mut b = Bytes::from_slice(env, b"QSFN");
    b.append(&contract.clone().to_xdr(env));
    b.append(&func.clone().to_xdr(env));
    env.crypto().sha256(&b).to_bytes()
}

/// Which program answers at this address now. A contract that has been given
/// other code is another contract. `None`: nothing there that could be called.
pub fn code(env: &Env, contract: &Address) -> Option<BytesN<32>> {
    match contract.executable()? {
        Executable::Wasm(hash) => Some(hash),
        Executable::StellarAsset => Some(BytesN::from_array(env, &[1; 32])),
        Executable::Account => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, MuxedAddress as _},
        vec, Error, IntoVal, I256, U256,
    };

    fn read(env: &Env, args: Vec<Val>) -> Option<(u32, u32)> {
        let mut n = Names::new(env);
        n.read(env, &args).then(|| (n.who.len(), n.marks.len()))
    }

    #[test]
    fn what_can_stand_for_somebody() {
        let e = &Env::default();
        let one = |v: Val| read(e, vec![e, v]).unwrap();
        let a = Address::generate(e);
        assert_eq!(one(a.into_val(e)), (1, 0));
        let long = "abcdefghijklmnopqrstuvwxyz";
        for v in [
            Bytes::from_array(e, &[0]).into_val(e),
            BytesN::from_array(e, &[7; 32]).into_val(e),
            String::from_str(e, "x").into_val(e),
            U256::from_u32(e, 1).into_val(e),
            I256::from_i32(e, -1).into_val(e),
            Symbol::new(e, &long[..25]).into_val(e),
        ] {
            assert_eq!(one(v), (0, 1), "{v:?}");
        }
        // Nothing that a program could read somebody out of, but who knows.
        let strange = Error::from_contract_error(1).into_val(e);
        assert_eq!(read(e, vec![e, strange]), None);
        for v in [
            ().into_val(e),
            true.into_val(e),
            u32::MAX.into_val(e),
            i32::MIN.into_val(e),
            u64::MAX.into_val(e),
            i64::MIN.into_val(e),
            u128::MAX.into_val(e),
            i128::MIN.into_val(e),
            Timepoint::from_unix(e, u64::MAX).into_val(e),
            Duration::from_seconds(e, u64::MAX).into_val(e),
            Bytes::new(e).into_val(e),
            String::from_str(e, "").into_val(e),
            Symbol::new(e, "").into_val(e),
            Symbol::new(e, &long[..9]).into_val(e),
            Symbol::new(e, &long[..24]).into_val(e),
        ] {
            assert_eq!(one(v), (0, 0), "{v:?}");
        }
    }

    #[test]
    fn a_number_behind_an_address_is_a_second_name() {
        let e = &Env::default();
        let g = Address::from_str(
            e,
            "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ",
        );
        let m = |n: u64| MuxedAddress::new(&g, n).into_val(e);
        assert_eq!(read(e, vec![e, m(1)]), Some((1, 1)));
        assert_eq!(read(e, vec![e, m(1), m(1), m(2)]), Some((1, 2)));
        assert_eq!(read(e, vec![e, g.into_val(e), m(1)]), Some((1, 1)));
    }

    #[test]
    fn it_looks_three_deep_and_says_where_it_ends() {
        let e = &Env::default();
        let a = Address::generate(e);
        let list = |v: Val| -> Val { vec![e, v].into_val(e) };
        let value = |v: Val| -> Val { Map::from_array(e, [(1u32, v)]).into_val(e) };
        let key = |v: Val| -> Val { Map::from_array(e, [(v, 1u32)]).into_val(e) };
        let wraps: [&dyn Fn(Val) -> Val; 3] = [&list, &value, &key];
        for x in wraps {
            for y in wraps {
                let three = x(y(x(a.into_val(e))));
                assert_eq!(read(e, vec![e, three]), Some((1, 0)));
                assert_eq!(read(e, vec![e, y(three)]), None);
            }
        }
    }

    #[test]
    fn it_counts_to_24() {
        let e = &Env::default();
        let some = |n: u32, m: u32| {
            let mut l: Vec<Val> = Vec::new(e);
            (0..n).for_each(|_| l.push_back(Address::generate(e).into_val(e)));
            (0..m).for_each(|i| l.push_back(U256::from_u32(e, i).into_val(e)));
            l
        };
        assert_eq!(read(e, some(24, 0)), Some((24, 0)));
        assert_eq!(read(e, some(10, 14)), Some((10, 14)));
        assert_eq!(read(e, some(25, 0)), None);
        assert_eq!(read(e, some(11, 14)), None);
        // The same one again is still one.
        let twice = some(20, 0);
        let mut l = twice.clone();
        l.append(&twice);
        assert_eq!(read(e, l), Some((20, 0)));
    }

    #[test]
    fn a_function_has_one_name_for_each_contract() {
        let e = &Env::default();
        let (a, b) = (Address::generate(e), Address::generate(e));
        let f = |s| Symbol::new(e, s);
        assert_eq!(function(e, &a, &f("x")), function(e, &a, &f("x")));
        assert_ne!(function(e, &a, &f("x")), function(e, &b, &f("x")));
        assert_ne!(function(e, &a, &f("x")), function(e, &a, &f("y")));
        assert_eq!(code(e, &a), None);
        let sac = e.register_stellar_asset_contract_v2(a).address();
        assert_eq!(code(e, &sac), Some(BytesN::from_array(e, &[1; 32])));
    }
}
