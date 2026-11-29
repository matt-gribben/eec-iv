//! Strategy identity: which program (strategy) an image runs, and which calibration it carries,
//! taken from the code itself rather than from a file name.
//!
//! - [`StrategyId`]: a hash of the program the static walk finds: every instruction it reaches
//!   (with its address), the interrupt vectors (0x2010-0x201F) and the inline argument bytes
//!   after calls. Two images get the same id exactly when all of these are identical (barring a
//!   hash collision). Jump-table cells are not in it (see "Table cells are not program" below).
//! - [`CalibrationId`]: a hash of the ROM bytes that are not part of the program (the data), so
//!   catch codes of one strategy get one strategy id and different calibration ids.
//! - [`Identity::key`] qualifies the strategy id with [`IDENTITY_SCHEME`] (`v3-2c550ab8...`).
//!   Ids from different schemes are not comparable.
//! - [`Fingerprint`]: a second, much weaker record that does not depend on the walk or the
//!   sandbox, for matching ids across scheme changes.
//! - [`Verdict`]: whether the image looks like an 8061 program at all.
//!
//! # The walk
//!
//! The walk is static: no emulated run of the strategy decides what is code, so the result
//! depends only on the image's bytes. It starts at the reset address (0x2000) and follows every
//! way control can leave an instruction: fall-through, jumps, conditional jumps, `djnz`, bit
//! jumps, calls and `skip` (which continues at its address + 2). FACT: the 8061 has no indirect
//! jump or call instruction; EEC-IV code jumps indirectly by pushing an address and executing
//! `ret`. The walk handles the patterns the A9L listing (`testdata/A9L_lst.txt`) and the other
//! public images show:
//!
//! 1. **Return addresses pushed as constants** (`push 2151` before `push [R30]; ret` in A9L's
//!    background loop). The pushed address is code.
//! 2. **Jump tables** (`push [R30]` or `push [R3a+717e]` followed by a `ret` within 12
//!    instructions): a list of code addresses. The table's base comes from the instruction
//!    (long index) or from the `ldw`, `ad2w` or `ad3w` that set the register just before. A9L's
//!    background task lists (0x218a) and self-test procedure lists (0x7168-0x71d6) are found
//!    this way. Up to `MAX_TABLE_MISSES` (8) entries in a row may fail, because tables mix
//!    procedures with parameter addresses (A9L 0x71dc holds 9169, a calibration address) and an
//!    index may start past the first entries (HOG0's task table at 0x2284). A scan only stops at
//!    code already reached, so it can read past the end of its table: A9L's table at 0x71c0
//!    is followed by the routine 0x71f4 (one of its own entries), whose bytes at 0x71f6 read as
//!    the address 0x91d7, inside a calibration table. That is allowed (DC's table at 0x23f2
//!    runs into the routine 0x2402 and then into a second table at 0x240e that no site
//!    reaches otherwise); the adjacency rule below keeps such entries out of the calibration.
//!
//!    **Table cells are not program.** Every cell a scan read whose value is the address of
//!    reached code is a pointer ([`CodeMap::is_pointer`]): the walk depends on it (a scan goes on
//!    past it, and an entry reached only through it would be lost without it), but it is hashed
//!    with the calibration, not the strategy. FACT (2026-11-19): DC's table at 0x89b0 holds
//!    records that mix code pointers with data words (8a9a 2569 5900 5e0b, 7531 257d c900 5e0b,
//!    ...), so a value that equals a code address may be data. Scheme 1 hashed every such cell,
//!    and setting the data word at 0x89f0 from 0x0600 to 0x2000 moved DC's id. Scheme 2 hashed
//!    only the cell through which the walk first reached each entry, but which cell that is
//!    depends on scan order: a data word read before the real cell and set to the same entry took
//!    its place (DC 0x89b7 5e -> 86, DC 0x89e8 := 0x813c, A9L 0x2284 := 0x2c61, each with the
//!    reached program unchanged). No rule that picks cells by their value can tell such a word
//!    from a real cell, so scheme 3 hashes none. Hashing every cell from a table's base to the
//!    last entry its scan accepted would not help: DC's accepted cells at 0x89ee and 0x89f8 have
//!    the data word 0x89f0 between them. The cost: any table cell pointed at another routine the
//!    walk reaches keeps the strategy id (only the calibration id moves), as long as the reached
//!    program stays the same. That covers two cells swapped, and also one cell redirected so that
//!    a routine drops out of a dispatch list while it is still reached another way: A9L
//!    0x218a := 0x235d runs check_KAM twice and Check_ConsoleD no longer in the background list,
//!    and the image is still GUFB and still matches the A9L definition. FACT (2026-11-20): of 507
//!    edits of A9L's 169 cells the scans read (each set to the entries of the next three cells by
//!    address that hold a different entry), 297, in 99 cells, kept the GUFB id; every one of
//!    those reached the same 8022 instructions and still matched the A9L definition
//!    (`table_cell_edits_in_a9l_keep_the_strategy_id_only_with_the_program`, ignored by
//!    default). The walk cannot tell such an edit from a calibration edit.
//! 3. **Inline arguments after a call.** Some routines read the bytes that follow their
//!    caller's `call` and return past them (A9L `Get_par` at 0x3695 serves the filters at
//!    0x3654 and 0x365e: `call 365e` is followed by two argument bytes). Some never return to
//!    the call (A9L `Test_IO` at 0x7a76 reads four bytes and returns to its caller's caller;
//!    ANY1 0x3979 replaces its return address with 0x366b). The walk finds out by running the
//!    callee in a sandbox: a copy of the machine fresh from reset, with the call's real return
//!    address on the stack, watchdog off and interrupts blocked, until a `ret` comes back
//!    through that stack slot or the slot above it ([`call_arguments`]). The sandbox always
//!    starts from the same state, and first runs with the calibration hidden (ROM data reads
//!    return 0 outside the argument bytes), so the answer depends on the program, not on the
//!    calibration (`Walker::sandbox` has the cases and the fallback).
//!
//! Interrupt vectors (0x2010-0x201F, research `08-emulator-notes/tables.md` §4), pushed
//! addresses and table entries are **candidates**. Each is walked on its own first and accepted
//! only if everything it reaches decodes to legal 8061 instructions inside the ROM, never runs
//! off the end of memory, never starts an instruction inside another one (except one byte into
//! a signed multiply or divide, which is its unsigned form: HOG0 0x9248/0x9249) or inside a
//! vector or inline argument, returns or joins reached code somewhere, reaches at least 3 new
//! instructions unless it joins reached code, has at most 1 unusual instruction in `ODD_PER`
//! (50) (one naming a word register at an odd address, a `skip`, or a `reti` outside an
//! interrupt vector), and does not start in fill or a repeating table
//! (`Walker::looks_like_fill`). (Table cells do not block a candidate: a scan can read past
//! its table into code that is not reached yet.)
//!
//! **Adjacency.** A table entry is also accepted only when it **abuts the program found so
//! far** (the byte before it, after any FF padding, is code, a vector, an inline argument or a
//! table cell whose entry is reached code at that moment of the walk, pointer or not; or its
//! straight run of instructions ends where reached code starts) or has at least `MIN_ALONE`
//! (12) of its instructions in the 256 bytes from it (`near`; counting all it reaches let a data
//! entry that jumps into code not reached yet borrow that code's size). Real routines are packed
//! next to each other and to their tables; calibration bytes are not next to code. An entry
//! that passes everything but this waits, and is tried again whenever nothing else is left, so
//! a routine whose neighbours are found later is still accepted. FACT (2026-11-19, public
//! corpus): 1,073 of the 11,443 candidates the walk accepted before this rule reach only 1 or 2
//! new instructions (A9L 0x807e `ldw; sjmp`), so short candidates cannot simply be refused; the
//! one-byte change in A9L that turned 0x91d7 into `jump 2a52` (a cell of the accel enrichment
//! table at 0x91cb) was accepted only because it joined reached code; and of 76,000 start
//! addresses in 12 random fills of A9L's calibration region, 0.3 % pass the other checks, none
//! abuts the program and none reaches 12 instructions (measured with a probe no longer in the
//! repository, on an earlier rule set that counted every instruction reached rather than those
//! near the entry). Vectors are exempt (there are eight, at fixed addresses, and they are
//! hashed), and so are pushed addresses (FACT: of the 1,388 immediates pushed by code in the
//! public corpus that point into the ROM, the 33 the walk does not accept are all the console
//! 0xD009, in fill or junk; none points at calibration).
//! The cost: table entries that are short islands among unreached code are lost (A9L 0x80fe,
//! 0x8121 and 0x812d, one `scall` each). Table entries that do not follow a `ret`, `reti`,
//! `sjmp`, `jump` or FF padding are tried last, so that real code claims its bytes first.
//!
//! A jump or call into fill is not followed. A9L calls a console at 0xD006 and pushes 0xD009,
//! and the LA strategies' HSO 2 vector is 0xD004: FF in a 32 KB image, but junk such as D0D6D0D6
//! in some 56 KB copies. So a 32 KB image and its 56 KB copy reach the same code.
//!
//! INFERENCE: these checks keep calibration bytes out of the code. The evidence is empirical
//! (`research/09-calibrations/strategy-identity.md`, `tests/identity.rs`), and it is only as
//! wide as these tests:
//! - every catch code of a strategy in the public corpus gets the same id;
//! - each byte of A9L's defined tables and curves set to 00, FF, 80, 7F and its value XOR 5A
//!   leaves it unchanged;
//! - randomising the bytes in which the members of five strategies differ leaves it unchanged
//!   (120 fills in the test);
//! - randomising every data byte (not program, not a pointer cell) from 8 bytes after the last
//!   reached instruction to the checksum end leaves it unchanged in 67 of the 80 public images
//!   with a checksum range (120 seeds each, by hand). It does not in DC, DC/DE, LUX0/DE,
//!   LUX0/DB1, KID2/DA1 and VP1 (22 to 25 of 120 seeds): their last table runs on into that
//!   region, and a random word a scan reads there can point at real code, so the walk reaches
//!   different code. The seven GSALI images moved on one seed, where a random word led a scan
//!   to code not reached otherwise. These are limitations of the walk: every seed that moved an
//!   id changed the reached program;
//! - setting data words the scans read (in DC's, VP1's and A9L's tables) to table entries moves
//!   it only when the reached program moves;
//! - on A9L the walk reaches no byte the listing calls data.
//!
//! # Versioning
//!
//! The ids depend on this walk (its rules and constants) and on the emulator that runs the
//! sandbox (its timer timing decides how long A9L's `Test_IO` waits). [`IDENTITY_SCHEME`] names
//! the rules; it goes up whenever a change to the walk, the hashes or the emulator moves any id
//! of the public corpus (`tests/data/identity-golden.tsv` fails then). Ids pinned elsewhere (the
//! verified A9L set in `tables.rs`) carry the scheme ([`StrategyKey`]) and must be regenerated
//! (`cargo run --release --example identity_groups -- --golden`, see the example).
//!
//! # The calibration region
//!
//! [`CalibrationId`] hashes the bytes that are not part of the program inside the image's
//! checksummed range, when the image carries an A9L-style checksum table (a word pair
//! `2000, end` whose 16-bit word sum over 0x2000..=end is zero, the same search as
//! `roms/validate_bin.py`), plus the data above that range: each 32-byte block above it that is
//! not fill (`periodic`, the same test as the walk's) adds its bytes that are not program. So
//! curves a patched image keeps above its checksum (A9L2: 0xD660-0xD756) count, and junk does
//! not. Without a checksum table it hashes up to the last byte that is not 0xFF. So the 32 KB
//! and 56 KB copies of one image agree whenever the checksum is found and the 56 KB copy is
//! padded with FF or with junk that repeats; a junk-filled copy without a valid checksum gets a
//! different calibration id (its junk is hashed). Limitation: a fill-like block above the
//! checksum (for example a curve of equal values) that is edited into another fill-like block
//! does not change the id.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::str::FromStr;

use crate::bus::Bus;
use crate::cpu::{Cpu, Event, SP_ADDR};
use crate::decode::{decode, AOp, AluOp, Instr, Kind, LdKind, Size};

/// The rules the ids are computed by. Ids (and [`StrategyKey`]s) of different schemes must not
/// be compared. History: 1 = this module as of 2026-11-19 (code, vectors, inline arguments and
/// accepted table cells in the strategy id; adjacency rule; data above the checksum in the
/// calibration id). 2 = the same walk; only the table cells through which the walk reached an
/// entry are program and hashed (scheme 1 also hashed every cell a scan read whose value was the
/// address of reached code, so one data word in DC's table at 0x89b0 could move the id). 3 = the
/// same walk; no table cell is hashed into the strategy id, and all are hashed with the
/// calibration (under scheme 2 a data word read before the real cell, set to the same entry,
/// took its place in the hash). These are the 8061's; an 8065 image's ids are
/// [`IDENTITY_SCHEME_8065`].
pub const IDENTITY_SCHEME: u32 = 3;

/// The rules an 8065 image's ids are computed by ([`crate::identity65`]). History: until
/// 2026-11-29 the 8065 ids were computed under [`IDENTITY_SCHEME`] 3, with the call sandbox run
/// from a fresh machine (memory expansion off, so every access went to bank 8 and a
/// `rombank n; call` was measured in the wrong routine). 4 = the call sandbox runs as the module
/// does after start-up, with expansion on and the data bank the start-up selects
/// ([`crate::identity65::data_bank_after_start`]); images whose reached code makes no
/// ROMBANK-prefixed cross-bank call keep the same id value, under the new scheme number. A
/// separate number keeps every 8061 key as it is.
pub const IDENTITY_SCHEME_8065: u32 = 4;

/// Whether `scheme` is one this build computes (the 8061's or the 8065's).
pub fn is_current_scheme(scheme: u32) -> bool {
    scheme == IDENTITY_SCHEME || scheme == IDENTITY_SCHEME_8065
}

/// FNV-1a, 64 bit.
#[derive(Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
    fn byte(&mut self, b: u8) {
        self.0 ^= b as u64;
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
    }
    fn word(&mut self, a: u16) {
        self.byte(a as u8);
        self.byte((a >> 8) as u8);
    }
    fn bytes(&mut self, s: &[u8]) {
        for &b in s {
            self.byte(b);
        }
    }
    /// The 64-bit hash folded to 32 bits.
    fn fold(&self) -> u32 {
        (self.0 ^ (self.0 >> 32)) as u32
    }
}

/// Hash of the program a strategy runs (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StrategyId(pub u64);

/// Hash of an image's calibration data (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CalibrationId(pub u64);

impl StrategyId {
    /// Eight hex digits, for display.
    pub fn short(&self) -> String {
        format!("{:08x}", self.0 >> 32)
    }
}

impl CalibrationId {
    /// Eight hex digits, for display.
    pub fn short(&self) -> String {
        format!("{:08x}", self.0 >> 32)
    }
}

/// Sixteen hex digits, no scheme (use [`StrategyKey`] where ids are stored or compared).
impl fmt::Display for StrategyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl fmt::Display for CalibrationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

fn parse_hex16(s: &str) -> Result<u64, String> {
    if s.len() != 16 {
        return Err(format!("expected 16 hex digits, got {s:?}"));
    }
    u64::from_str_radix(s, 16).map_err(|e| format!("{s:?}: {e}"))
}

impl FromStr for StrategyId {
    type Err = String;
    fn from_str(s: &str) -> Result<StrategyId, String> {
        parse_hex16(s).map(StrategyId)
    }
}

impl FromStr for CalibrationId {
    type Err = String;
    fn from_str(s: &str) -> Result<CalibrationId, String> {
        parse_hex16(s).map(CalibrationId)
    }
}

/// A strategy id with the scheme it was computed by. Written `v3-2c550ab8f545f046`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StrategyKey {
    pub scheme: u32,
    pub id: StrategyId,
}

impl fmt::Display for StrategyKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "v{}-{}", self.scheme, self.id)
    }
}

impl FromStr for StrategyKey {
    type Err = String;
    /// Parses `v<scheme>-<16 hex digits>`.
    fn from_str(s: &str) -> Result<StrategyKey, String> {
        let (v, id) = s.split_once('-').ok_or_else(|| format!("{s:?}: expected v<scheme>-<id>"))?;
        let scheme = v.strip_prefix('v').and_then(|n| n.parse().ok()).ok_or_else(|| format!("{s:?}: bad scheme {v:?}"))?;
        Ok(StrategyKey { scheme, id: id.parse()? })
    }
}

/// Whether the image looks like an 8061 program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// Not an 8061 program, or not one the walk can read; the ids are still computed but mean
    /// little. The text says why.
    Unknown(String),
}

impl Verdict {
    pub fn is_ok(&self) -> bool {
        *self == Verdict::Ok
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::Ok => write!(f, "ok"),
            Verdict::Unknown(why) => write!(f, "unknown: {why}"),
        }
    }
}

/// A record of the image that needs no walk and no sandbox, so it does not change with
/// [`IDENTITY_SCHEME`]. It is much weaker than the strategy id (it sees a few dozen
/// instructions), and is meant for one job: when the scheme changes, find which images an old,
/// pinned id belonged to, so the pin can be regenerated from them ([`Fingerprint::compatible`]).
/// FACT (`tests/identity.rs`): in the public corpus the images of one strategy id always have
/// compatible fingerprints; the 53 strategy ids have 37 different reset paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fingerprint {
    /// Address of the checksum table's `2000, end` word pair (the catalog's `@addr`), when its
    /// range sums to zero. `None` when no such table is found (an edited calibration whose
    /// checksum was not corrected, such as GUFB S0Z).
    pub checksum_table: Option<u16>,
    /// Hash of the reset path: from 0x2000, up to 64 instructions along fall-through and
    /// unconditional jumps, stepping over calls, with their addresses.
    pub reset_path: u64,
}

impl Fingerprint {
    /// Whether two images may run the same strategy: the same reset path, and the same checksum
    /// table where both have one.
    pub fn compatible(&self, other: &Fingerprint) -> bool {
        self.reset_path == other.reset_path && (self.checksum_table.is_none() || other.checksum_table.is_none() || self.checksum_table == other.checksum_table)
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.checksum_table {
            Some(a) => write!(f, "ck@{a:04x}-reset{:016x}", self.reset_path),
            None => write!(f, "ck@none-reset{:016x}", self.reset_path),
        }
    }
}

/// What the walk found and how.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WalkStats {
    /// Interrupt vectors (of 8) that point at reached code after the walk.
    pub vectors: usize,
    /// Addresses pushed as immediates and accepted as code.
    pub pushed: usize,
    /// `push [..]; ret` sites whose table base was found.
    pub table_sites: usize,
    /// Table entries accepted as candidates (code the walk reached through a jump-table cell).
    pub table_entries: usize,
    /// Candidates (vectors, pushed addresses, table entries) rejected.
    pub rejected: usize,
    /// Candidates that passed every check but adjacency and were never accepted.
    pub not_adjacent: usize,
    /// Call sites followed by inline argument bytes, and the bytes they skip.
    pub arg_sites: usize,
    pub arg_bytes: usize,
    /// Jump and call targets not followed because they point into fill (outside the program).
    pub outside: usize,
    /// Call sites analysed in the sandbox.
    pub sandbox_runs: usize,
    /// Paths from the reset address that ended at an illegal opcode (8065 code, data).
    pub illegal_stops: usize,
    /// Paths from the reset address that ran into fill, or off the end of memory.
    pub fill_stops: usize,
    pub off_end: usize,
    /// Instructions from the reset address that overlap another at a different boundary.
    pub conflicts: usize,
}

const CODE: u8 = 1;
const START: u8 = 2;
/// Program bytes that are not instructions: vectors and inline arguments.
const STRUCT: u8 = 4;
/// During the walk: a table cell whose entry was accepted. Counts for adjacency, not for clashes
/// (a scan can run past its table into code not reached yet).
const CELL: u8 = 8;
/// After the walk: a byte of a table cell the walk read whose value is the address of reached
/// code (not program; see [`CodeMap::is_pointer`]).
const POINTER: u8 = 16;

/// The bytes the walk reached as code.
#[derive(Clone)]
pub struct CodeMap {
    flags: Vec<u8>,
    pub stats: WalkStats,
    /// Inline-argument length found at each call site that has some (call address, bytes).
    pub arg_sites: Vec<(u16, u8)>,
    /// Jump-table cells the walk read whose value is the address of reached code: (cell
    /// address, entry), by cell address. Not program (see the module docs).
    pub table_cells: Vec<(u16, u16)>,
    /// The computed-jump sites (`push [..]; ret`) whose table the walk scanned, by site, each
    /// with the cells of [`CodeMap::table_cells`] its scan read. Not hashed: the program
    /// database (`crate::program`) uses it to tie a table's entries to the code that jumps
    /// through it.
    pub table_sites: Vec<TableSite>,
    /// Candidates the walk accepted (each a reached instruction start), ascending: addresses
    /// pushed as constants, and jump-table entries. A table entry's cell can stop counting as a
    /// table cell when later code covers it, so some of these are in no [`TableSite::cells`];
    /// [`TableSite::entries`] still lists them. Not hashed.
    pub pushed_entries: Vec<u16>,
    pub table_entries: Vec<u16>,
    /// Reached call sites whose callee never returns to them: it reads its inline arguments
    /// (the count is in [`CodeMap::arg_sites`]) and returns to its caller's caller, so control
    /// does not continue after the call. Not hashed (the inline argument bytes are).
    pub abandoning: Vec<u16>,
    /// An 8065 image's walk over all its banks ([`crate::identity65`]); the flags above then
    /// describe the boot bank only.
    pub banked: Option<std::sync::Arc<crate::identity65::Walk65>>,
}

/// A computed-jump site and the table its scan read (see [`CodeMap::table_sites`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableSite {
    /// The `push [..]` instruction.
    pub site: u16,
    /// The table's first cell.
    pub base: u16,
    /// The cells read that hold the address of reached code, ascending.
    pub cells: Vec<u16>,
    /// The accepted table entries its scan read, ascending (including entries whose cell is
    /// no longer a table cell).
    pub entries: Vec<u16>,
}

impl CodeMap {
    /// Whether `addr` is part of a reached instruction.
    pub fn is_code(&self, addr: u16) -> bool {
        self.flags[addr as usize] & CODE != 0
    }

    /// Whether `addr` belongs to the program: an instruction, a vector or an inline argument.
    /// Everything else is data, jump-table cells included (see [`CodeMap::is_pointer`]).
    pub fn is_program(&self, addr: u16) -> bool {
        self.flags[addr as usize] & (CODE | STRUCT) != 0
    }

    /// Whether `addr` is a byte of a table cell the walk read whose value is the address of
    /// reached code ([`CodeMap::table_cells`]): a real pointer to code, or data that happens to
    /// equal such an address (DC's table at 0x89b0 mixes both). Not program: hashed with the
    /// calibration, not the strategy. But the walk depends on it: an entry reached only through
    /// it is lost without it, and a scan stops after `MAX_TABLE_MISSES` cells in a row that are
    /// not such addresses, so changing one can end a scan before a later entry.
    pub fn is_pointer(&self, addr: u16) -> bool {
        self.flags[addr as usize] & POINTER != 0
    }

    /// Whether a reached instruction starts at `addr`.
    pub fn is_start(&self, addr: u16) -> bool {
        self.flags[addr as usize] & START != 0
    }

    /// Reached instruction start addresses, ascending.
    pub fn starts(&self) -> impl Iterator<Item = u16> + '_ {
        (0..=0xFFFFu32).map(|a| a as u16).filter(|&a| self.is_start(a))
    }

    /// Number of bytes reached as code.
    pub fn code_bytes(&self) -> usize {
        self.flags.iter().filter(|&&f| f & CODE != 0).count()
    }

    pub fn instructions(&self) -> usize {
        self.flags.iter().filter(|&&f| f & START != 0).count()
    }
}

/// An image's strategy and calibration identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// [`IDENTITY_SCHEME`] when computed.
    pub scheme: u32,
    pub strategy: StrategyId,
    pub calibration: CalibrationId,
    pub verdict: Verdict,
    pub fingerprint: Fingerprint,
    /// Bytes and instructions reached as code.
    pub code_bytes: usize,
    pub instructions: usize,
    /// The range hashed for the calibration (inclusive), the data bytes hashed in it, and the
    /// data bytes hashed above it (non-fill blocks above the checksum end).
    pub data_range: (u16, u16),
    pub data_bytes: usize,
    pub data_above: usize,
    /// End address of the image's own checksum range, if an A9L-style table was found.
    pub checksum_end: Option<u16>,
    pub stats: WalkStats,
}

impl Identity {
    /// The strategy id with its scheme (`v3-...`).
    pub fn key(&self) -> StrategyKey {
        StrategyKey { scheme: self.scheme, id: self.strategy }
    }
}

/// Walks the image on `bus` and hashes its code and data.
pub fn identify(bus: &Bus) -> Identity {
    let map = code_map(bus);
    identify_with(bus, &map)
}

/// Fewest reached instructions for a real program (the smallest in the public corpus, the 8 KB
/// `openeec-AA/aa.bin`, reaches 2,000; the others 4,000 and more).
const MIN_PROGRAM: usize = 1000;

/// [`identify`] with a code map already walked.
pub fn identify_with(bus: &Bus, map: &CodeMap) -> Identity {
    if let Some(w) = &map.banked {
        return identify65(bus, map, w);
    }
    let mut s = Fnv::new();
    for a in map.starts() {
        let ins = decode(a, |x| bus.peek8(x));
        s.word(a);
        for i in 0..ins.len as u16 {
            s.byte(bus.peek8(a.wrapping_add(i)));
        }
    }
    // The rest of the program, each part behind a tag byte.
    s.byte(0xA1);
    for a in VECTORS {
        s.byte(bus.peek8(a));
    }
    s.byte(0xA2);
    for &(site, n) in &map.arg_sites {
        let len = decode(site, |x| bus.peek8(x)).len as u16;
        s.word(site);
        s.byte(n);
        for i in 0..n as u16 {
            s.byte(bus.peek8(site.wrapping_add(len + i)));
        }
    }

    let checksum = checksum_table(bus);
    let checksum_end = checksum.map(|(_, e)| e);
    let lo = bus.rom_start;
    let hi = checksum_end.unwrap_or_else(|| last_programmed(bus));
    let mut c = Fnv::new();
    let mut data_bytes = 0;
    let hash = |c: &mut Fnv, a: u16| {
        c.word(a);
        c.byte(bus.peek8(a));
    };
    for a in lo as u32..=hi as u32 {
        if !map.is_program(a as u16) {
            hash(&mut c, a as u16);
            data_bytes += 1;
        }
    }
    let mut data_above = 0;
    if let Some(end) = checksum_end {
        let mut b = end as u32 + 1;
        while b <= 0xFFFF {
            let n = (0x10000 - b).min(FILL_WINDOW as u32);
            let fill = if n == FILL_WINDOW as u32 { periodic(bus, b as u16) } else { (b..b + n).all(|a| bus.peek8(a as u16) == 0xFF) };
            if !fill {
                for a in b..b + n {
                    if !map.is_program(a as u16) {
                        hash(&mut c, a as u16);
                        data_above += 1;
                    }
                }
            }
            b += n;
        }
    }

    let st = &map.stats;
    let verdict = if st.illegal_stops > 0 {
        Verdict::Unknown(format!("{} paths from the reset address end at an opcode the 8061 does not have (8065 code, or not code)", st.illegal_stops))
    } else if periodic(bus, crate::cpu::RESET_PC) || st.fill_stops > 0 {
        Verdict::Unknown("the reset path runs into fill".into())
    } else if st.off_end > 0 {
        Verdict::Unknown("the reset path runs off the end of memory".into())
    } else if map.instructions() < MIN_PROGRAM {
        Verdict::Unknown(format!("only {} instructions reached", map.instructions()))
    } else {
        Verdict::Ok
    };
    Identity {
        scheme: IDENTITY_SCHEME,
        strategy: StrategyId(s.0),
        calibration: CalibrationId(c.0),
        verdict,
        fingerprint: fingerprint(bus),
        code_bytes: map.code_bytes(),
        instructions: map.instructions(),
        data_range: (lo, hi),
        data_bytes,
        data_above,
        checksum_end,
        stats: map.stats.clone(),
    }
}

/// The identity of an 8065 image from its banked walk (EEC-V V3b; [`crate::identity65`]):
/// the strategy id hashes every reached instruction by (bank, address) in bank order, each
/// bank's 40 vector words and the inline-argument sites; the calibration id hashes every other
/// byte of each bank from 0x2000. The file order of the banks enters neither.
fn identify65(bus: &Bus, map: &CodeMap, w: &crate::identity65::Walk65) -> Identity {
    use crate::identity65::bytes;
    let mut s = Fnv::new();
    s.byte(0x65);
    for (&(b, a), &n) in &w.starts {
        s.byte(b);
        s.word(a);
        for x in bytes(bus, b, a, n as u16) {
            s.byte(x);
        }
    }
    s.byte(0xA1);
    for &b in &w.banks {
        s.byte(b);
        for x in bytes(bus, b, 0x2010, 0x50) {
            s.byte(x);
        }
    }
    s.byte(0xA2);
    for &(at, n) in &w.arg_sites {
        let b = at.bank.expect("banked");
        let len = w.starts[&(b, at.addr)] as u16;
        s.byte(b);
        s.word(at.addr);
        s.byte(n);
        for x in bytes(bus, b, at.addr.wrapping_add(len), n as u16) {
            s.byte(x);
        }
    }
    let mut c = Fnv::new();
    let mut data_bytes = 0;
    for &b in &w.banks {
        for a in 0x2000..=0xFFFFu32 {
            let a = a as u16;
            if !w.is_program(b, a) {
                c.byte(b);
                c.word(a);
                c.byte(bus.rom65(b, a));
                data_bytes += 1;
            }
        }
    }
    let verdict = if w.instructions() < MIN_PROGRAM { Verdict::Unknown(format!("only {} instructions reached", w.instructions())) } else { Verdict::Ok };
    Identity {
        scheme: IDENTITY_SCHEME_8065,
        strategy: StrategyId(s.0),
        calibration: CalibrationId(c.0),
        verdict,
        fingerprint: fingerprint(bus),
        code_bytes: w.code_bytes(),
        instructions: w.instructions(),
        data_range: (0x2000, 0xFFFF),
        data_bytes,
        data_above: 0,
        // The 8061-style checksum table a single-bank image (P3M) has, as the 8061 walk gave it.
        checksum_end: checksum_table(bus).map(|(_, e)| e),
        stats: map.stats.clone(),
    }
}

/// The interrupt vector bytes (8 words).
const VECTORS: std::ops::Range<u16> = 0x2010..0x2020;

/// The walk-free fingerprint of the image (see [`Fingerprint`]).
pub fn fingerprint(bus: &Bus) -> Fingerprint {
    let mut h = Fnv::new();
    let mut a = crate::cpu::RESET_PC;
    for _ in 0..64 {
        let ins = decode(a, |x| bus.peek8(x));
        h.word(a);
        for i in 0..ins.len as u16 {
            h.byte(bus.peek8(a.wrapping_add(i)));
        }
        a = match ins.kind {
            Kind::Ret | Kind::Reti | Kind::Illegal(_) => break,
            Kind::Sjmp { target } | Kind::Jump { target } => target,
            Kind::Skip => a.wrapping_add(2),
            _ => a.wrapping_add(ins.len as u16),
        };
    }
    Fingerprint { checksum_table: checksum_table(bus).map(|(t, _)| t), reset_path: h.0 }
}

/// How the reached code of two images compares, instruction by instruction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CodeDiff {
    /// Instructions both walks reached at the same address with the same bytes.
    pub same: usize,
    /// Instructions both walks reached at the same address whose bytes differ (patched code).
    pub changed: usize,
    /// Of `changed`, those that differ only in an immediate operand (the same instruction with
    /// another constant).
    pub changed_constant: usize,
    /// Instructions only one walk reached.
    pub only_a: usize,
    pub only_b: usize,
}

impl CodeDiff {
    /// `same` divided by (`same` + `changed` + the larger of `only_a` and `only_b`): the share
    /// of instructions with identical bytes, counting the larger side's extra instructions as
    /// different.
    pub fn similarity(&self) -> f64 {
        let n = self.same + self.changed + self.only_a.max(self.only_b);
        if n == 0 { 0.0 } else { self.same as f64 / n as f64 }
    }
}

/// One reached instruction, as a [`CodeSignature`] keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SigEntry {
    /// The bank (8 on an 8061, whose one space is bank 8).
    pub bank: u8,
    pub addr: u16,
    /// FNV-1a of the instruction's bytes, folded to 32 bits.
    pub bytes: u32,
    /// The same of its length, signed prefix and kind with any immediate operand zeroed, so
    /// two instructions that differ only in a constant have the same shape.
    pub shape: u32,
}

/// The reached code of an image without its bytes: enough to compare another image's code
/// with it ([`compare_signatures`]) when that image is not at hand. The built-in definitions
/// keep one for each strategy they are verified on (`tables::Definition::references`).
#[derive(Clone, PartialEq, Eq)]
pub struct CodeSignature {
    /// A name for people (`GUFB`).
    pub name: String,
    pub key: StrategyKey,
    pub entries: Vec<SigEntry>,
}

impl fmt::Debug for CodeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CodeSignature({} {}, {} instructions)", self.name, self.key, self.entries.len())
    }
}

const SIG_MAGIC: &[u8; 8] = b"EECSIG\x00\x01";
/// Version 2: each entry carries its bank (an 8065 image's signature).
const SIG_MAGIC_BANKED: &[u8; 8] = b"EECSIG\x00\x02";

impl CodeSignature {
    /// The reached code of the image on `bus`.
    pub fn of(bus: &Bus, map: &CodeMap, name: &str, key: StrategyKey) -> CodeSignature {
        if let Some(w) = &map.banked {
            // Every bank, in bank order (not file order, so a remapped image keeps it).
            let entries = w
                .starts
                .iter()
                .map(|(&(bank, a), &n)| {
                    let ins = crate::identity65::instr(bus, bank, a);
                    let mut b = Fnv::new();
                    for x in crate::identity65::bytes(bus, bank, a, n as u16) {
                        b.byte(x);
                    }
                    let mut s = Fnv::new();
                    s.bytes(format!("{} {} {:?} {:?}", ins.len, ins.signed, ins.rombank, without_constant(ins.kind)).as_bytes());
                    SigEntry { bank, addr: a, bytes: b.fold(), shape: s.fold() }
                })
                .collect();
            return CodeSignature { name: name.into(), key, entries };
        }
        let entries = map
            .starts()
            .map(|a| {
                let ins = decode(a, |x| bus.peek8(x));
                let mut b = Fnv::new();
                for i in 0..ins.len as u16 {
                    b.byte(bus.peek8(a.wrapping_add(i)));
                }
                let mut s = Fnv::new();
                s.bytes(format!("{} {} {:?}", ins.len, ins.signed, without_constant(ins.kind)).as_bytes());
                SigEntry { bank: crate::image::BOOT_BANK, addr: a, bytes: b.fold(), shape: s.fold() }
            })
            .collect();
        CodeSignature { name: name.into(), key, entries }
    }

    /// Binary form: magic, scheme (u32), id (u64), name length (u8) and name, entry count
    /// (u32), then per entry addr (u16), bytes (u32), shape (u32); little-endian. Version 2
    /// (any entry outside bank 8) puts the bank (u8) before each entry's address.
    pub fn to_bytes(&self) -> Vec<u8> {
        let banked = self.entries.iter().any(|e| e.bank != crate::image::BOOT_BANK);
        let mut v = if banked { SIG_MAGIC_BANKED.to_vec() } else { SIG_MAGIC.to_vec() };
        v.extend_from_slice(&self.key.scheme.to_le_bytes());
        v.extend_from_slice(&self.key.id.0.to_le_bytes());
        v.push(self.name.len() as u8);
        v.extend_from_slice(self.name.as_bytes());
        v.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for e in &self.entries {
            if banked {
                v.push(e.bank);
            }
            v.extend_from_slice(&e.addr.to_le_bytes());
            v.extend_from_slice(&e.bytes.to_le_bytes());
            v.extend_from_slice(&e.shape.to_le_bytes());
        }
        v
    }

    pub fn from_bytes(b: &[u8]) -> Option<CodeSignature> {
        let banked = b.starts_with(SIG_MAGIC_BANKED);
        let mut p = if banked { b.strip_prefix(SIG_MAGIC_BANKED)? } else { b.strip_prefix(SIG_MAGIC)? };
        let mut take = |n: usize| -> Option<&[u8]> {
            let (h, t) = (p.get(..n)?, p.get(n..)?);
            p = t;
            Some(h)
        };
        let scheme = u32::from_le_bytes(take(4)?.try_into().ok()?);
        let id = u64::from_le_bytes(take(8)?.try_into().ok()?);
        let n = take(1)?[0] as usize;
        let name = String::from_utf8(take(n)?.to_vec()).ok()?;
        let count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let bank = if banked { take(1)?[0] } else { crate::image::BOOT_BANK };
            let e = take(10)?;
            entries.push(SigEntry { bank, addr: u16::from_le_bytes([e[0], e[1]]), bytes: u32::from_le_bytes(e[2..6].try_into().ok()?), shape: u32::from_le_bytes(e[6..10].try_into().ok()?) });
        }
        take(1).is_none().then_some(CodeSignature { name, key: StrategyKey { scheme, id: StrategyId(id) }, entries })
    }
}

/// Compares two signatures (see [`CodeDiff`]; `a` is the first).
pub fn compare_signatures(a: &CodeSignature, b: &CodeSignature) -> CodeDiff {
    let mut d = CodeDiff::default();
    let bm: HashMap<(u8, u16), SigEntry> = b.entries.iter().map(|e| ((e.bank, e.addr), *e)).collect();
    for ea in &a.entries {
        match bm.get(&(ea.bank, ea.addr)) {
            Some(eb) if eb.bytes == ea.bytes => d.same += 1,
            Some(eb) => {
                d.changed += 1;
                d.changed_constant += (eb.shape == ea.shape) as usize;
            }
            None => d.only_a += 1,
        }
    }
    let am: BTreeSet<(u8, u16)> = a.entries.iter().map(|e| (e.bank, e.addr)).collect();
    d.only_b = b.entries.iter().filter(|e| !am.contains(&(e.bank, e.addr))).count();
    d
}

/// Compares the code two images reach (see [`CodeDiff`]).
pub fn compare(a: &Bus, a_map: &CodeMap, b: &Bus, b_map: &CodeMap) -> CodeDiff {
    let key = StrategyKey { scheme: IDENTITY_SCHEME, id: StrategyId(0) };
    compare_signatures(&CodeSignature::of(a, a_map, "a", key), &CodeSignature::of(b, b_map, "b", key))
}

/// `kind` with its immediate operand zeroed.
fn without_constant(kind: Kind) -> Kind {
    let z = |a: AOp| if let AOp::Imm(_) = a { AOp::Imm(0) } else { a };
    match kind {
        Kind::Alu3 { op, size, a, b, d } => Kind::Alu3 { op, size, a: z(a), b, d },
        Kind::Alu2 { op, size, a, b } => Kind::Alu2 { op, size, a: z(a), b },
        Kind::Ld { kind, a, b } => Kind::Ld { kind, a: z(a), b },
        Kind::St { size, a, b } => Kind::St { size, a: z(a), b },
        Kind::Push { a } => Kind::Push { a: z(a) },
        k => k,
    }
}

fn plausible_end(e: u32) -> bool {
    e > 0x2100 && e & 1 == 0
}

/// The A9L-style checksum table: (address of the `2000, end` word pair, last byte of the range).
/// The pair's 16-bit word sum over 0x2000..=end is zero; `end` is the last word, so the range
/// ends at `end + 1`.
fn checksum_table(bus: &Bus) -> Option<(u16, u16)> {
    let w = |a: u32| bus.peek16(a as u16);
    let sum = |end: u32| (0x2000..=end).step_by(2).fold(0u16, |s, a| s.wrapping_add(w(a)));
    (bus.rom_start as u32..0xFFFC)
        .step_by(2)
        .filter(|&a| w(a) == 0x2000)
        .map(|a| (a, w(a + 2) as u32))
        .find(|&(_, e)| plausible_end(e) && sum(e) == 0)
        .map(|(a, e)| (a as u16, e as u16 + 1))
}

/// Last byte of the A9L-style checksum range (see [`checksum_table`]).
pub fn checksum_end(bus: &Bus) -> Option<u16> {
    checksum_table(bus).map(|(_, e)| e)
}

/// The last ROM address whose byte is not 0xFF.
fn last_programmed(bus: &Bus) -> u16 {
    (bus.rom_start as u32..=0xFFFF).rev().find(|&a| bus.peek8(a as u16) != 0xFF).unwrap_or(bus.rom_start as u32) as u16
}

/// Whether the `FILL_WINDOW` bytes from `v` repeat with a period of 1, 2 or 4 bytes in at
/// least `FILL_PERCENT` of places (see `Walker::looks_like_fill`).
fn periodic(bus: &Bus, v: u16) -> bool {
    let w: Vec<u8> = (0..FILL_WINDOW).map(|i| bus.peek8(v.wrapping_add(i))).collect();
    [1usize, 2, 4].iter().any(|&p| {
        let same = (p..w.len()).filter(|&i| w[i] == w[i - p]).count();
        same * 100 >= FILL_PERCENT * (w.len() - p)
    })
}

/// How the call instruction at `site` comes back when its callee runs in the sandbox (see the
/// module docs): `Some((n, true))` returns past `n` inline argument bytes, `Some((n, false))`
/// reads `n` bytes and then returns to its caller's caller, `None` was not settled.
pub fn call_arguments(bus: &Bus, site: u16) -> Option<(u8, bool)> {
    let ins = decode(site, |x| bus.peek8(x));
    let (Kind::Call { target } | Kind::Scall { target }) = ins.kind else { return None };
    match Walker::new(bus).sandbox(target, site.wrapping_add(ins.len as u16)) {
        CallEnd::Returns(n) => Some((n, true)),
        CallEnd::Abandons(n) => Some((n, false)),
        CallEnd::Unknown => None,
    }
}

/// Runs the static walk on the image on `bus` (an 8065 image: [`code_map65`]).
pub fn code_map(bus: &Bus) -> CodeMap {
    if bus.x65.is_some() {
        return code_map65(bus);
    }
    let mut w = Walker::new(bus);
    w.run();
    let mut stats = std::mem::take(&mut w.stats);
    let is_start = |f: &[u8], a: u16| f[a as usize] & START != 0;
    // Only sites inside the code count (sandboxes also ran for rejected candidates).
    let mut arg_sites: Vec<(u16, u8)> = w
        .args
        .iter()
        .filter_map(|(&a, &e)| match e {
            CallEnd::Returns(n) | CallEnd::Abandons(n) if n > 0 && is_start(&w.flags, a) => Some((a, n)),
            _ => None,
        })
        .collect();
    arg_sites.sort();
    stats.arg_sites = arg_sites.len();
    stats.arg_bytes = arg_sites.iter().map(|&(_, n)| n as usize).sum();
    // Table cells (see the module docs): every cell a scan read whose value is the address of
    // reached code, when the cell itself is not code. None is program: which cell the walk
    // reached an entry through depends on scan order, and a data word can equal an entry.
    let cells: BTreeMap<u16, u16> = w
        .cells
        .iter()
        .filter(|&&(cell, v)| is_start(&w.flags, v) && w.flags[cell as usize] & CODE == 0 && w.flags[cell as usize + 1] & CODE == 0)
        .copied()
        .collect();
    stats.table_entries = w.table_accepted.iter().filter(|&&v| is_start(&w.flags, v)).count();
    stats.not_adjacent = w.waiting.keys().filter(|&&v| !is_start(&w.flags, v)).count();
    // The final program structure (cells marked during the walk may since have been dropped).
    let mut flags = w.flags;
    for f in flags.iter_mut() {
        *f &= !(STRUCT | CELL | POINTER);
    }
    for a in VECTORS {
        flags[a as usize] |= STRUCT;
    }
    for &(site, n) in &arg_sites {
        let len = decode(site, |x| bus.peek8(x)).len as u16;
        for i in 0..n as u16 {
            flags[site.wrapping_add(len + i) as usize] |= STRUCT;
        }
    }
    for &cell in cells.keys() {
        for b in [cell, cell + 1] {
            if flags[b as usize] & STRUCT == 0 {
                flags[b as usize] |= POINTER;
            }
        }
    }
    let mut table_sites: Vec<TableSite> = w
        .scans
        .iter()
        .filter(|&&(site, _)| is_start(&flags, site))
        .map(|&(site, base)| {
            let mut c: Vec<u16> = w.cell_sites.iter().filter(|&&(_, s)| s == site).map(|&(c, _)| c).filter(|c| cells.contains_key(c)).collect();
            c.sort_unstable();
            c.dedup();
            let mut e: Vec<u16> = w
                .cells
                .iter()
                .zip(&w.cell_sites)
                .filter(|&(&(_, v), &(_, s))| s == site && w.table_accepted.contains(&v) && is_start(&flags, v))
                .map(|(&(_, v), _)| v)
                .collect();
            e.sort_unstable();
            e.dedup();
            TableSite { site, base, cells: c, entries: e }
        })
        .collect();
    table_sites.sort_by_key(|t| t.site);
    let mut abandoning: Vec<u16> = w.args.iter().filter(|&(&a, e)| matches!(e, CallEnd::Abandons(_)) && is_start(&flags, a)).map(|(&a, _)| a).collect();
    abandoning.sort_unstable();
    let table_entries: Vec<u16> = w.table_accepted.iter().copied().filter(|&v| is_start(&flags, v)).collect();
    let mut pushed_entries: Vec<u16> = w.pushed_accepted.iter().copied().filter(|&v| is_start(&flags, v)).collect();
    pushed_entries.sort_unstable();
    pushed_entries.dedup();
    CodeMap { flags, stats, arg_sites, table_cells: cells.into_iter().collect(), table_sites, pushed_entries, table_entries, abandoning, banked: None }
}

/// The banked walk of an 8065 image ([`crate::identity65::walk`]), with the boot bank's part as
/// the plain map (what the lookup details and the table hooks read).
fn code_map65(bus: &Bus) -> CodeMap {
    let w = crate::identity65::walk(bus);
    let boot = crate::image::BOOT_BANK;
    let mut flags = vec![0u8; 0x10000];
    for (&(b, a), &n) in w.starts.range((boot, 0)..=(boot, 0xFFFF)) {
        debug_assert_eq!(b, boot);
        flags[a as usize] |= START;
        for i in 0..n as u32 {
            flags[(a as u32 + i).min(0xFFFF) as usize] |= CODE;
        }
    }
    for f in &mut flags[0x2010..0x2060] {
        *f |= STRUCT;
    }
    let mut arg_sites = Vec::new();
    for &(at, n) in w.arg_sites.iter().filter(|(at, _)| at.bank == Some(boot)) {
        arg_sites.push((at.addr, n));
        let len = w.starts[&(boot, at.addr)] as u16;
        for i in 0..n as u16 {
            flags[at.addr.wrapping_add(len + i) as usize] |= STRUCT;
        }
    }
    let stats = WalkStats {
        vectors: w.banks.len() * 40,
        pushed: w.pushed_kept,
        rejected: w.pushed_refused,
        arg_sites: w.arg_sites.len(),
        arg_bytes: w.arg_sites.iter().map(|&(_, n)| n as usize).sum(),
        illegal_stops: w.illegal_stops,
        ..WalkStats::default()
    };
    CodeMap { flags, stats, arg_sites, table_cells: Vec::new(), table_sites: Vec::new(), pushed_entries: Vec::new(), table_entries: Vec::new(), abandoning: Vec::new(), banked: Some(std::sync::Arc::new(w)) }
}

// ------------------------------------------------------------------------- the walker

/// Most instructions a candidate may add (a whole strategy is about 10,000).
const MAX_CANDIDATE: usize = 40_000;
/// A candidate may have one unusual instruction per this many: a word register at an odd
/// address (`odd_word_register`), a `skip`, or (outside an interrupt routine) a `reti`. Code
/// seldom has them; calibration bytes walked as code often do.
const ODD_PER: usize = 50;
/// Table entries that may fail in a row before a scan stops.
const MAX_TABLE_MISSES: usize = 8;
/// Longest jump table scanned, in entries.
const MAX_TABLE: usize = 96;
/// Sandbox budget per call site, in instructions.
const SANDBOX_STEPS: usize = 200_000;
/// Fill test window (bytes) and repeat share (percent); see `Walker::looks_like_fill`.
const FILL_WINDOW: u16 = 32;
const FILL_PERCENT: usize = 60;
/// Most inline-argument bytes accepted after a call.
const MAX_ARGS: u16 = 16;
/// Stack top for the sandbox: RAM, below the ROM and above every strategy's own stack.
const SANDBOX_SP: u16 = 0x1F00;
/// Most FF padding bytes between a candidate and the program it abuts.
const MAX_PAD: u32 = 32;
/// A table entry that does not abut the program is still accepted when at least this many of its
/// instructions lie in the `NEAR` bytes from it (see [`near`]). FACT (2026-11-19, measured with
/// a probe no longer in the repository, on an earlier rule set that counted every instruction a
/// candidate reaches, which is never fewer than `near` counts): randomising A9L's calibration
/// region (12 fills, 76,000 start addresses) never gave a passing candidate of more than 11
/// instructions; one ANY1 fill (13,500 addresses) gave one of 16. The current rule is checked
/// by the randomisation tests in `tests/identity.rs`, not by these figures. Real routines found
/// only through a table are often longer.
const MIN_ALONE: usize = 12;

/// Where a candidate came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Vector,
    Pushed,
    Table,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Accepted,
    Rejected,
    /// Passed every check but adjacency; tried again later.
    Waiting,
}

struct Walker<'a> {
    bus: &'a Bus,
    lo: u16,
    flags: Vec<u8>,
    /// How each call site comes back.
    args: HashMap<u16, CallEnd>,
    template: Cpu,
    stats: WalkStats,
    /// Table sites already scanned.
    tables_done: BTreeSet<u16>,
    /// Every table cell scanned: (cell address, entry).
    cells: Vec<(u16, u16)>,
    /// Every table scan: (site, base); and each cell scanned with the site that read it.
    scans: Vec<(u16, u16)>,
    cell_sites: Vec<(u16, u16)>,
    /// Table entries accepted as candidates (the walk reached their code through a cell; counted
    /// in `WalkStats::table_entries`).
    table_accepted: BTreeSet<u16>,
    /// Pushed addresses accepted as candidates.
    pushed_accepted: Vec<u16>,
    /// Walking an interrupt vector (where `reti` is expected).
    isr: bool,
    /// Table entries that do not look like routine starts, tried last.
    weak: BTreeSet<u16>,
    /// Candidates already tried.
    tried: BTreeSet<u16>,
    /// Candidates waiting to abut the program.
    waiting: BTreeMap<u16, Origin>,
    /// Reached `push` instructions: of an immediate (address, value), and through a register
    /// (possible jump-table sites).
    push_imm: BTreeMap<u16, u16>,
    push_ind: BTreeSet<u16>,
}

/// How a call came back in the sandbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CallEnd {
    /// Returned to the call's address + length + n (n inline argument bytes).
    Returns(u8),
    /// Dropped its return address after reading n argument bytes, and returned to its
    /// caller's caller. The bytes after the arguments are not walked from this call.
    Abandons(u8),
    /// Ran out of budget or hit an illegal opcode: assumed to return normally.
    Unknown,
}

/// The straight run of a candidate's instructions from `v`: each one starting where the one
/// before it ends. Returns how many, and the address just after the last (0x10000 if the run
/// reaches the end of memory).
fn straight_run(v: u16, list: &[(u16, u8)]) -> (usize, u32) {
    let lens: HashMap<u16, u8> = list.iter().copied().collect();
    let (mut a, mut n) = (v as u32, 0);
    while a <= 0xFFFF {
        let Some(&len) = lens.get(&(a as u16)) else { break };
        a += len as u32;
        n += 1;
    }
    (n, a)
}

/// How many of a candidate's instructions start within `NEAR` bytes from `v` onwards. A real
/// routine keeps most of its instructions right after its entry; a candidate made of data that
/// jumps away into code not reached yet does not (in CBAZA FCL0 with a randomised calibration,
/// a table entry at 0xfd71 was `jump 2fdd` and then 897 real instructions).
fn near(v: u16, list: &[(u16, u8)]) -> usize {
    list.iter().filter(|&&(a, _)| a >= v && (a as u32) < v as u32 + NEAR).count()
}

/// See [`near`].
const NEAR: u32 = 0x100;

/// Whether `op` is `ret`, and the length of a `call` (3) or `scall` (2) with that opcode (else
/// 0). The decoder agrees for every opcode (`tests::opcode_kind_agrees_with_the_decoder`).
fn opcode_kind(op: u8) -> (bool, u16) {
    match op {
        0xF0 => (true, 0),
        0xEF => (false, 3),
        0x28..=0x2F => (false, 2),
        _ => (false, 0),
    }
}

/// Where control can go after an instruction.
enum Next {
    To(u16),
    OffEnd,
}

impl<'a> Walker<'a> {
    fn new(bus: &'a Bus) -> Walker<'a> {
        let mut b = bus.clone();
        b.periph = crate::periph::Periph::new();
        for x in b.mem[..bus.rom_start as usize].iter_mut() {
            *x = 0;
        }
        b.input_ports.clear();
        // Routines run alone may wait longer than a watchdog period (A9L's output tests wait
        // 0x5161 timer ticks for the A/D to settle), and nothing services it in the sandbox.
        b.periph.watchdog_enabled = false;
        // An interrupt entered in the same step as the callee's `ret` would hide where the
        // `ret` went.
        b.periph.irq_blocked = true;
        let mut template = Cpu::new(b);
        template.reset();
        let mut flags = vec![0; 0x10000];
        for a in VECTORS {
            flags[a as usize] |= STRUCT;
        }
        Walker {
            bus,
            lo: bus.rom_start,
            flags,
            args: HashMap::new(),
            template,
            stats: WalkStats::default(),
            tables_done: BTreeSet::new(),
            scans: Vec::new(),
            cell_sites: Vec::new(),
            pushed_accepted: Vec::new(),
            cells: Vec::new(),
            table_accepted: BTreeSet::new(),
            weak: BTreeSet::new(),
            isr: false,
            tried: BTreeSet::new(),
            waiting: BTreeMap::new(),
            push_imm: BTreeMap::new(),
            push_ind: BTreeSet::new(),
        }
    }

    fn ins(&self, a: u16) -> Instr {
        decode(a, |x| self.bus.peek8(x))
    }

    fn run(&mut self) {
        // The reset address is code by definition (FACT: the 8061 starts at 0x2000).
        let reset = self.explore(crate::cpu::RESET_PC, false).unwrap_or_default();
        self.commit(&reset);
        let vectors: Vec<u16> = (0..8u16).map(|k| self.bus.peek16(0x2010 + 2 * k)).collect();
        self.isr = true;
        for &v in &vectors {
            self.try_candidate(v, Origin::Vector);
        }
        self.isr = false;
        loop {
            let mut progress = false;
            // Pushed return addresses first: they are the most certain.
            for v in self.pushed_targets() {
                if self.try_candidate(v, Origin::Pushed) == Outcome::Accepted {
                    progress = true;
                }
            }
            if progress {
                continue;
            }
            // Then one jump table at a time, lowest site first, so that the code after a
            // table is usually known (and stops the scan) before the table is read.
            if let Some((site, base)) = self.next_table() {
                self.scan_table(site, base);
                continue;
            }
            // Then the table entries that do not look like the start of a routine, one at a
            // time; any new code may bring more pushes and tables.
            if let Some(v) = self.weak.pop_first() {
                if self.flags[v as usize] & START == 0 {
                    self.try_candidate(v, Origin::Table);
                }
                continue;
            }
            // Last, candidates that now abut the program.
            if !self.retry_waiting() {
                break;
            }
        }
        self.stats.vectors = vectors.iter().filter(|&&v| self.flags[v as usize] & START != 0).count();
    }

    /// Reads the jump table at `base` (used by the `push [..]; ret` at `site`). An entry that
    /// starts like a routine is tried now; others wait in `weak` (see [`Walker::routine_start`]).
    fn scan_table(&mut self, site: u16, base: u16) {
        self.tables_done.insert(site);
        self.stats.table_sites += 1;
        self.scans.push((site, base));
        let mut misses = 0;
        for i in 0..MAX_TABLE as u32 {
            let cell = base as u32 + 2 * i;
            if cell + 1 > 0xFFFF || cell < self.lo as u32 || (self.flags[cell as usize] | self.flags[cell as usize + 1]) & CODE != 0 {
                break;
            }
            let v = self.bus.peek16(cell as u16);
            self.cells.push((cell as u16, v));
            self.cell_sites.push((cell as u16, site));
            let ok = if self.flags[v as usize] & START != 0 {
                true
            } else if self.waiting.contains_key(&v) {
                // Not a miss: it may yet be accepted.
                misses = 0;
                continue;
            } else if !self.routine_start(v) {
                if v >= self.lo && !self.tried.contains(&v) {
                    self.weak.insert(v);
                }
                false
            } else {
                self.try_candidate(v, Origin::Table) == Outcome::Accepted
            };
            if ok {
                self.mark_cell(cell as u16);
                misses = 0;
            } else {
                // Some bad entries are allowed: tables mix procedure addresses with parameter
                // addresses (A9L 0x71dc: 9169, a calibration address), and an index may start
                // past the first entries (HOG0's task table at 0x2284).
                misses += 1;
                if misses == MAX_TABLE_MISSES {
                    break;
                }
            }
        }
    }

    fn mark_cell(&mut self, cell: u16) {
        self.flags[cell as usize] |= CELL;
        self.flags[cell as usize + 1] |= CELL;
    }

    /// Whether the bytes before `v` end a routine (`ret`, `reti`, FF padding, `sjmp`, `jump`),
    /// as they do before most routines a table points to (95 of A9L's 108 table targets). A
    /// table entry that is not, such as the console entry 0xC006 in AKC0 (inside `call 6649`
    /// at 0xC005), is tried only after everything else, so that real code claims its bytes
    /// first.
    fn routine_start(&self, v: u16) -> bool {
        if v < self.lo.wrapping_add(3) {
            return false;
        }
        let b = |k: u16| self.bus.peek8(v - k);
        matches!(b(1), 0xF0 | 0xF1 | 0xFF) || (0x20..=0x27).contains(&b(2)) || b(3) == 0xE7
    }

    fn commit(&mut self, list: &[(u16, u8)]) {
        for &(a, len) in list {
            self.flags[a as usize] |= START;
            match self.ins(a).kind {
                Kind::Push { a: AOp::Imm(t) } => {
                    self.push_imm.insert(a, t);
                }
                Kind::Push { a: AOp::Indirect(_) | AOp::IndirectInc(_) | AOp::ShortIdx(..) | AOp::LongIdx(..) } => {
                    self.push_ind.insert(a);
                }
                _ => {}
            }
            for i in 0..len as u16 {
                self.flags[a.wrapping_add(i) as usize] |= CODE;
            }
            // Inline arguments after a call are program too.
            if let Some(CallEnd::Returns(n) | CallEnd::Abandons(n)) = self.args.get(&a) {
                for i in 0..*n as u16 {
                    self.flags[a.wrapping_add(len as u16 + i) as usize] |= STRUCT;
                }
            }
        }
    }

    /// Accepting candidate `v` (from `origin`): commits its code and counts it.
    fn accept(&mut self, v: u16, origin: Origin, list: &[(u16, u8)]) {
        self.commit(list);
        match origin {
            Origin::Vector => {}
            Origin::Pushed => {
                self.stats.pushed += 1;
                self.pushed_accepted.push(v);
            }
            Origin::Table => {
                self.table_accepted.insert(v);
                let cells: Vec<u16> = self.cells.iter().filter(|&&(_, e)| e == v).map(|&(c, _)| c).collect();
                for c in cells {
                    self.mark_cell(c);
                }
            }
        }
    }

    /// Walks a candidate entry on its own and keeps it if it passes (see the module docs).
    fn try_candidate(&mut self, v: u16, origin: Origin) -> Outcome {
        if self.waiting.contains_key(&v) {
            return Outcome::Waiting;
        }
        if v < self.lo || self.flags[v as usize] & START != 0 {
            return Outcome::Rejected;
        }
        if self.flags[v as usize] & CODE != 0 || !self.tried.insert(v) {
            return Outcome::Rejected;
        }
        // Stricter than for direct targets: the bytes from the candidate alone must not look like
        // fill or a repeating table (BAN1 has a table of console entries; one, 0xC006, points
        // into its calibration at 00 00 .. FF 80 00 80 00, which decodes cleanly).
        if v as u32 + FILL_WINDOW as u32 > 0x10000 || periodic(self.bus, v) {
            self.stats.rejected += 1;
            return Outcome::Rejected;
        }
        match self.explore(v, true) {
            Some(list) if self.placed(v, origin, &list) => {
                self.accept(v, origin, &list);
                Outcome::Accepted
            }
            Some(_) => {
                self.waiting.insert(v, origin);
                Outcome::Waiting
            }
            None => {
                self.stats.rejected += 1;
                Outcome::Rejected
            }
        }
    }

    /// Tries the waiting candidates again, lowest first; accepts the first that now abuts the
    /// program. Drops those that no longer pass. Returns whether one was accepted.
    fn retry_waiting(&mut self) -> bool {
        let list: Vec<(u16, Origin)> = self.waiting.iter().map(|(&v, &o)| (v, o)).collect();
        for (v, origin) in list {
            if self.flags[v as usize] & (START | CODE) != 0 {
                self.waiting.remove(&v);
                continue;
            }
            match self.explore(v, true) {
                Some(code) if self.placed(v, origin, &code) => {
                    self.waiting.remove(&v);
                    self.accept(v, origin, &code);
                    return true;
                }
                Some(_) => {}
                None => {
                    self.waiting.remove(&v);
                    self.stats.rejected += 1;
                }
            }
        }
        false
    }

    /// Whether a candidate that passed `explore` may be accepted where it is (see the module
    /// docs): vectors and pushed addresses always; table entries when they abut the program or
    /// have at least `MIN_ALONE` instructions near their entry.
    fn placed(&self, v: u16, origin: Origin, list: &[(u16, u8)]) -> bool {
        origin != Origin::Table || near(v, list) >= MIN_ALONE || self.abuts(v, list)
    }

    /// Whether a candidate at `v` whose instructions are `list` abuts the program found so far:
    /// the byte before `v` (after up to `MAX_PAD` FF bytes) is program, or the straight run of
    /// its instructions from `v` ends (after FF padding) where a reached instruction starts.
    fn abuts(&self, v: u16, list: &[(u16, u8)]) -> bool {
        let program = |a: u32| self.flags[a as usize] & (CODE | STRUCT | CELL) != 0;
        let mut p = v as u32;
        for _ in 0..=MAX_PAD {
            if p <= self.lo as u32 {
                break;
            }
            p -= 1;
            if program(p) {
                return true;
            }
            if self.bus.peek8(p as u16) != 0xFF {
                break;
            }
        }
        let end = straight_run(v, list).1;
        for a in end..=(end + MAX_PAD).min(0xFFFF) {
            if self.flags[a as usize] & START != 0 {
                return true;
            }
            if self.bus.peek8(a as u16) != 0xFF {
                return false;
            }
        }
        false
    }

    /// A direct jump or call target in fill is outside the program (A9L calls a console at
    /// 0xD006 and pushes 0xD009; in its 32 KB image that is FF). It is not followed or run.
    fn outside(&mut self, t: u16) -> bool {
        let out = t < self.lo || (self.flags[t as usize] & START == 0 && self.looks_like_fill(t));
        self.stats.outside += out as usize;
        out
    }

    /// Whether `v` sits inside fill: the 32 bytes before it and the 32 bytes from it both
    /// repeat with a period of 1, 2 or 4 bytes in at least 60 % of places. EPROM fill does
    /// (FF, F0F0, D0D6 with a few bits flipped, A0BFA0AE). Code does not: the highest share in
    /// a window starting at any instruction in the A9L listing is 46 %. Both sides are tested
    /// because real code ends in FF padding (`ret` then FF) and starts after it.
    /// An address too close to either end of the ROM to test counts as fill only at the top.
    fn looks_like_fill(&self, v: u16) -> bool {
        if v as u32 + FILL_WINDOW as u32 > 0x10000 {
            return true;
        }
        if (v as u32) < self.lo as u32 + FILL_WINDOW as u32 {
            return false;
        }
        periodic(self.bus, v) && periodic(self.bus, v - FILL_WINDOW)
    }

    /// The instructions reachable from `entry` that are not reached yet, as (address, length).
    ///
    /// For the reset walk (`speculative` false) paths that hit an illegal opcode, run into fill
    /// or run off the end of memory just stop (and are counted, for the verdict). A candidate
    /// (`speculative`) is rejected (`None`) if any path hits an illegal opcode, runs off the end
    /// of memory, or starts an instruction inside another one or inside a vector or inline
    /// argument; if no path returns or joins reached code; if it adds fewer than 3 instructions
    /// without joining reached code; or if more than 1 in [`ODD_PER`] of its instructions is
    /// unusual (a word register at an odd address, a `skip`, a `reti` outside an interrupt
    /// routine). The last two reject the short
    /// runs that random calibration bytes decode to; adjacency ([`Walker::abuts`]) is checked
    /// by the caller.
    fn explore(&mut self, entry: u16, speculative: bool) -> Option<Vec<(u16, u8)>> {
        let mut new: Vec<(u16, u8)> = Vec::new();
        let mut local: HashMap<u16, u8> = HashMap::new();
        // Bytes claimed by `new`, to detect clashes inside the candidate itself.
        let mut claimed: HashMap<u16, u16> = HashMap::new();
        let mut work = vec![entry];
        // Whether some path returns (`ret`/`reti`) or joins reached code, and whether one joins.
        let mut ends = false;
        let mut joins = false;
        // Unusual instructions (see `ODD_PER`).
        let mut odd = 0;
        while let Some(a) = work.pop() {
            if self.flags[a as usize] & START != 0 {
                ends = true;
                joins = true;
                continue;
            }
            if local.contains_key(&a) {
                continue;
            }
            if a < self.lo {
                if speculative {
                    return None;
                }
                continue;
            }
            if !speculative && a != entry && a as u32 >= self.lo as u32 + FILL_WINDOW as u32 && a as u32 + FILL_WINDOW as u32 <= 0x10000 && self.looks_like_fill(a) {
                self.stats.fill_stops += 1;
                continue;
            }
            let ins = self.ins(a);
            if a as u32 + ins.len as u32 > 0x10000 {
                if speculative {
                    return None;
                }
                self.stats.off_end += 1;
                continue;
            }
            if matches!(ins.kind, Kind::Illegal(_)) {
                if speculative {
                    return None;
                }
                self.stats.illegal_stops += 1;
                continue;
            }
            odd += (odd_word_register(&ins) || matches!(ins.kind, Kind::Skip) || (matches!(ins.kind, Kind::Reti) && !self.isr)) as usize;
            // Clash: a byte of this instruction already belongs to another instruction. One
            // overlap is code: an entry one byte into a signed (FE-prefixed) multiply or divide
            // runs the unsigned form on the same bytes (HOG0 0x9248 `sml2w` and 0x9249 `ml2w`).
            let fe_pair = |x: u16, y: u16| (x.wrapping_add(1) == y && self.bus.peek8(x) == 0xFE) || (y.wrapping_add(1) == x && self.bus.peek8(y) == 0xFE);
            let owner = |b: u16| {
                if self.flags[b as usize] & CODE == 0 {
                    return claimed.get(&b).copied();
                }
                (0..7u16).map(|k| b.wrapping_sub(k)).find(|&s| self.flags[s as usize] & START != 0)
            };
            let clash = (0..ins.len as u16).any(|i| owner(a + i).is_some_and(|s| s != a && !fe_pair(s, a)));
            let on_structure = (0..ins.len as u16).any(|i| self.flags[(a + i) as usize] & STRUCT != 0);
            if clash || (speculative && on_structure) {
                if speculative {
                    return None;
                }
                self.stats.conflicts += 1;
            }
            local.insert(a, ins.len);
            for i in 0..ins.len as u16 {
                claimed.entry(a + i).or_insert(a);
            }
            new.push((a, ins.len));
            ends |= matches!(ins.kind, Kind::Ret | Kind::Reti);
            if speculative && new.len() > MAX_CANDIDATE {
                return None;
            }
            for n in self.successors(&ins) {
                match n {
                    Next::To(t) => work.push(t),
                    Next::OffEnd => {
                        if speculative {
                            return None;
                        }
                        self.stats.off_end += 1;
                    }
                }
            }
        }
        if speculative && (!ends || (new.len() < 3 && !joins) || odd * ODD_PER > new.len()) {
            return None;
        }
        Some(new)
    }

    fn successors(&mut self, ins: &Instr) -> Vec<Next> {
        let next = ins.addr as u32 + ins.len as u32;
        let to = |t: u32| if t > 0xFFFF { Next::OffEnd } else { Next::To(t as u16) };
        match ins.kind {
            Kind::Skip => vec![to(ins.addr as u32 + 2)],
            Kind::Sjmp { target } | Kind::Jump { target } => {
                if self.outside(target) {
                    vec![]
                } else {
                    vec![Next::To(target)]
                }
            }
            Kind::Scall { target } | Kind::Call { target } => {
                if next > 0xFFFF {
                    return vec![Next::OffEnd];
                }
                if self.outside(target) {
                    return vec![to(next)];
                }
                match self.args_at(ins.addr, target, next as u16) {
                    CallEnd::Returns(n) => vec![Next::To(target), to(next + n as u32)],
                    CallEnd::Abandons(_) => vec![Next::To(target)],
                    CallEnd::Unknown => vec![Next::To(target), to(next)],
                }
            }
            Kind::JBit { target, .. } | Kind::Jcc { target, .. } | Kind::Djnz { target, .. } => {
                if self.outside(target) {
                    vec![to(next)]
                } else {
                    vec![Next::To(target), to(next)]
                }
            }
            Kind::Ret | Kind::Reti | Kind::Illegal(_) => vec![],
            _ => vec![to(next)],
        }
    }

    /// How the call at `site` comes back (cached per site: argument counts are per call site,
    /// since a routine may be entered with its arguments already partly read).
    fn args_at(&mut self, site: u16, callee: u16, ret: u16) -> CallEnd {
        if let Some(&e) = self.args.get(&site) {
            return e;
        }
        let e = self.sandbox(callee, ret);
        self.stats.sandbox_runs += 1;
        self.args.insert(site, e);
        e
    }

    /// Runs `callee` from reset state with `ret` as its return address and reports how it
    /// came back (see [`CallEnd`]). Interrupts are blocked (`Periph::irq_blocked`).
    ///
    /// First with the calibration hidden: data reads from the ROM return 0 except the
    /// `MAX_ARGS` bytes after the call and after every call the callee itself makes
    /// (`Bus::rom_data_windows`), so the answer depends on the program only. With every register
    /// zero, an indexed read such as CBAZA T4M0 0x3a23 `cmpb R18,[R82+94]` reads 0xFF94, a
    /// calibration byte, and that byte decided whether 0x3a1f returned or dropped its return
    /// address. Only if that run does not settle is the callee run on the real bytes (A9L
    /// `Test_IO` at 0x7a76 calls `Read_AD` at 0x222e, which reads its A/D channel list at
    /// 0x225f, a structure in the code area, until a negative byte; hidden, the list reads as
    /// zeros and never ends, while on the real bytes the call returns after 34,364 steps); an answer that drops the code after the call
    /// (`Abandons(0)`) is not trusted from that second run (T4M0's reset routine 0x2032, called
    /// from 0x2210, otherwise lost almost the whole program on some random calibrations).
    fn sandbox(&self, callee: u16, ret: u16) -> CallEnd {
        if callee < self.lo {
            return CallEnd::Unknown;
        }
        match self.sandbox_run(callee, ret, true) {
            CallEnd::Unknown => match self.sandbox_run(callee, ret, false) {
                CallEnd::Abandons(0) => CallEnd::Unknown,
                e => e,
            },
            e => e,
        }
    }

    /// One sandbox run; `mask` hides the calibration (see [`Walker::sandbox`]).
    fn sandbox_run(&self, callee: u16, ret: u16, mask: bool) -> CallEnd {
        let mut cpu = self.template.clone();
        let entry_sp = SANDBOX_SP - 4;
        cpu.bus.write16(SANDBOX_SP - 2, 0xFFFE);
        cpu.bus.write16(entry_sp, ret);
        cpu.bus.write16(SP_ADDR, entry_sp);
        cpu.pc = callee;
        if mask {
            cpu.bus.rom_data_windows = Some(vec![(ret, ret.saturating_add(MAX_ARGS))]);
        }
        for _ in 0..SANDBOX_STEPS {
            // From the opcode alone (`opcode_kind`), which is much cheaper than decoding twice.
            let (is_ret, call_len) = opcode_kind(cpu.bus.peek8(cpu.pc));
            if mask && call_len > 0 {
                let next = cpu.pc.wrapping_add(call_len);
                if let Some(w) = cpu.bus.rom_data_windows.as_mut() {
                    if !w.iter().any(|&(lo, _)| lo == next) {
                        w.push((next, next.saturating_add(MAX_ARGS)));
                    }
                }
            }
            let sp = cpu.sp();
            if is_ret && sp == entry_sp + 2 {
                // Returning through the slot above ours: the callee dropped its own return
                // address and goes back to its caller's caller (A9L Test_IO at 0x7a76 does,
                // after reading four argument bytes). The slot still holds what it last held.
                let d = cpu.bus.peek16(entry_sp).wrapping_sub(ret);
                return CallEnd::Abandons(if d <= MAX_ARGS { d as u8 } else { 0 });
            }
            match cpu.step() {
                Event::Illegal { .. } | Event::WatchdogReset => return CallEnd::Unknown,
                _ => {}
            }
            // Back in the caller. Usually through our slot (A9L Get_par at 0x3695 pops it,
            // advances it past the arguments and pushes it back first). A routine may also
            // replace the slot and return to the call's own return address through the slot
            // below (A9L Sub40 at 0x6f4e).
            let d = cpu.pc.wrapping_sub(ret);
            if is_ret && sp == entry_sp {
                // Through our slot but somewhere else: the callee replaced its return address
                // (ANY1 0x3979 pushes 0x366b in its place after reading four argument bytes),
                // so control never comes back after the call.
                return if d <= MAX_ARGS { CallEnd::Returns(d as u8) } else { CallEnd::Abandons(0) };
            }
            if is_ret && d == 0 {
                return CallEnd::Returns(0);
            }
        }
        CallEnd::Unknown
    }

    /// Immediates pushed by reached code that point into the ROM, not yet tried.
    fn pushed_targets(&self) -> Vec<u16> {
        self.push_imm.values().copied().filter(|&t| t >= self.lo && self.flags[t as usize] & START == 0 && !self.tried.contains(&t)).collect()
    }

    /// The lowest computed-jump site (`push [..]` followed by `ret`) not yet scanned whose table
    /// base is known: (site, base).
    fn next_table(&mut self) -> Option<(u16, u16)> {
        let sites: Vec<u16> = self.push_ind.iter().copied().filter(|a| !self.tables_done.contains(a)).collect();
        for a in sites {
            let ins = self.ins(a);
            let Kind::Push { a: op } = ins.kind else { continue };
            let (reg, disp) = match op {
                AOp::Indirect(r) | AOp::IndirectInc(r) => (r, 0u16),
                AOp::ShortIdx(r, d) => (r, d as i16 as u16),
                AOp::LongIdx(r, d) => (r, d),
                _ => continue,
            };
            if !self.ret_follows(a.wrapping_add(ins.len as u16)) {
                continue;
            }
            let base = match op {
                AOp::LongIdx(_, d) => Some(d),
                _ => self.register_constant(a, reg).map(|b| b.wrapping_add(disp)),
            };
            match base {
                Some(b) if b >= self.lo => return Some((a, b)),
                _ => {
                    self.tables_done.insert(a);
                }
            }
        }
        None
    }

    /// A `ret` within 12 instructions from `a`, along the fall-through path, before any
    /// unconditional jump, call or stack use other than pushing a constant. LHBL sets six base
    /// registers between its `push [R30]` and the `ret`; ANTI tests a flag and may push one more
    /// return address (`jnb B0,Reb,2174; an2b Reb,fe; push 7915; ret`).
    fn ret_follows(&self, mut a: u16) -> bool {
        for _ in 0..12 {
            let ins = self.ins(a);
            match ins.kind {
                Kind::Ret => return true,
                Kind::Unary { .. } | Kind::Shift { .. } | Kind::Alu2 { .. } | Kind::Alu3 { .. } | Kind::Ld { .. } | Kind::St { .. } | Kind::Nop | Kind::Di | Kind::Ei | Kind::Clc | Kind::Stc => {}
                Kind::Jcc { .. } | Kind::JBit { .. } | Kind::Push { a: AOp::Imm(_) } => {}
                _ => return false,
            }
            a = a.wrapping_add(ins.len as u16);
        }
        false
    }

    /// The constant a word register was given just before `site` (`ldw R,#k`, or a table base
    /// added with `ad2w R,#k` / `ad3w R,Rx,#k`), looking back through straight-line code. Any
    /// other write to the register first means the base is not a constant here.
    fn register_constant(&self, site: u16, reg: u8) -> Option<u16> {
        let mut a = site;
        for _ in 0..8 {
            // The reached instruction that ends where `a` starts.
            let prev = (1..=7u16).map(|n| a.wrapping_sub(n)).find(|&p| self.flags[p as usize] & START != 0 && p.wrapping_add(self.ins(p).len as u16) == a)?;
            let ins = self.ins(prev);
            let hits = |r: u8, bytes: u8| (r as u16) < reg as u16 + 2 && r as u16 + bytes as u16 > reg as u16;
            let wide = |s: Size| if s == Size::Byte { 1 } else { 2 };
            let written = match ins.kind {
                Kind::Ld { kind: LdKind::Ldw, a: AOp::Imm(k), b } if b == reg => return Some(k),
                Kind::Alu2 { op: AluOp::Add, size: Size::Word, a: AOp::Imm(k), b } if b == reg => return Some(k),
                Kind::Alu3 { op: AluOp::Add, size: Size::Word, a: AOp::Imm(k), d, .. } if d == reg => return Some(k),
                Kind::Unary { size, reg: r, .. } => hits(r, 2 * wide(size)),
                Kind::Shift { size, reg: r, .. } => hits(r, if size == Size::Dword { 4 } else { wide(size) }),
                Kind::Ld { kind, b, .. } => hits(b, if kind == LdKind::Ldb { 1 } else { 2 }),
                Kind::Alu2 { op: AluOp::Cmp, .. } => false,
                Kind::Alu2 { op, size, b, .. } => hits(b, if matches!(op, AluOp::Mul | AluOp::Div) { 4 } else { wide(size) }),
                Kind::Alu3 { op, size, d, .. } => hits(d, if op == AluOp::Mul { 4 } else { wide(size) }),
                Kind::Pop { a: AOp::Direct(r) } => hits(r, 2),
                Kind::St { .. } | Kind::Push { .. } | Kind::Pop { .. } | Kind::Nop | Kind::Di | Kind::Ei | Kind::Clc | Kind::Stc => false,
                _ => return None,
            };
            if written {
                return None;
            }
            a = prev;
        }
        None
    }
}

/// Whether `ins` names a word or double-word register at an odd address (as a direct operand,
/// destination or source). The 8061 aligns word registers, so real code rarely does this (FACT:
/// in the 113 public images the walk reaches such instructions in only 6, 1-2 each: AKC0, HUG2,
/// P5X0, ANTI, VET1 and M0M2; at least AKC0 0xB464 is a real patch); bytes that are not code
/// often do.
pub fn odd_word_register(ins: &Instr) -> bool {
    let odd = |r: u8| r & 1 == 1;
    let wide = |s: Size| s != Size::Byte;
    let a_odd = |a: AOp| matches!(a, AOp::Direct(r) if odd(r));
    match ins.kind {
        Kind::Unary { size, reg, .. } | Kind::Shift { size, reg, .. } => wide(size) && odd(reg),
        Kind::Norm { reg, .. } => odd(reg),
        Kind::Alu3 { op, size, a, b, d } => (wide(size) && (odd(b) || a_odd(a))) || ((wide(size) || op == AluOp::Mul) && odd(d)),
        Kind::Alu2 { op, size, a, b } => (wide(size) && a_odd(a)) || ((wide(size) || matches!(op, AluOp::Mul | AluOp::Div)) && odd(b)),
        Kind::Ld { kind, a, b } => match kind {
            LdKind::Ldw => odd(b) || a_odd(a),
            LdKind::Ldzbw | LdKind::Ldsbw => odd(b),
            LdKind::Ldb => false,
        },
        Kind::St { size, a, b } => wide(size) && (odd(b) || a_odd(a)),
        Kind::Push { a } | Kind::Pop { a } => a_odd(a),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opcode_kind_agrees_with_the_decoder() {
        for op in 0..=255u8 {
            let ins = decode(0x4000, |a| if a == 0x4000 { op } else { 0x10 });
            let call = matches!(ins.kind, Kind::Call { .. } | Kind::Scall { .. });
            let want = (matches!(ins.kind, Kind::Ret), if call { ins.len as u16 } else { 0 });
            assert_eq!(opcode_kind(op), want, "opcode {op:02x}: {ins:?}");
        }
    }

    #[test]
    fn near_counts_only_instructions_just_after_the_entry() {
        let list = [(0x9000, 3), (0x9003, 2), (0x2fdd, 4), (0x8fff, 1), (0x90ff, 1), (0x9100, 1)];
        assert_eq!(near(0x9000, &list), 3);
        assert_eq!(straight_run(0x9000, &list), (2, 0x9005));
    }

    #[test]
    fn fingerprints_are_compatible_when_one_lacks_a_checksum() {
        let f = |c: Option<u16>, r: u64| Fingerprint { checksum_table: c, reset_path: r };
        assert!(f(Some(0x786a), 1).compatible(&f(None, 1)));
        assert!(f(Some(0x786a), 1).compatible(&f(Some(0x786a), 1)));
        assert!(!f(Some(0x786a), 1).compatible(&f(Some(0x7826), 1)));
        assert!(!f(None, 1).compatible(&f(None, 2)));
    }
}

