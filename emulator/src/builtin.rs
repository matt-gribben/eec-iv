//! Constants generated from the built-in GUFB ledger by `build.rs` (`docs/plans/ledger-format.md`
//! §7.3). Unchanged tests use them as compile-time constants through their old paths; production
//! code reads the parsed ledger ([`crate::ledger`]) instead.

include!(concat!(env!("OUT_DIR"), "/builtin_gufb.rs"));
