//! The lookup census, probes, sweeps and axes as session commands (`docs/plans/analysis-workbench.md`
//! Part 4 §4.1-§4.2, phase LW1). [`crate::census`] turns what the conditions recorded into rows;
//! this module runs the conditions and the experiments.
//!
//! Every run here leaves the user's machine as it was: a census runs each condition in a session
//! of its own on this image and its edits; a probe and a sweep restore the machine and the
//! execution counts after their runs. A probe is an experiment (a calibration poke, a RAM write
//! or an input change on a second run): its result is evidence about the code, never a way to
//! make a check pass (AGENTS.md, simulation rule 5).

use super::*;
use crate::census::{self, CensusPlant};
use crate::debug::Expr;
use crate::program::{addr_of, loc_of, Loc};

impl Session {
    /// Where the strategy's ledger wires the census's bench inputs (`[signals]`): A/D channels
    /// and HSI pins only, as the bench drives them.
    // Gate: CONSUMERS[engine] "session census wiring" (PIP pulses per revolution; without an
    // engine profile the request's wiring or 4).
    fn ledger_wiring(&self) -> census::Wiring {
        let Some(l) = self.img().ledger.clone() else { return census::Wiring::default() };
        let pin = |names: &[&str], hsi: bool| {
            l.signals.iter().find(|s| names.iter().any(|n| s.name == *n || s.aliases.iter().any(|a| a == n))).and_then(|s| match s.pin {
                Pin::Ad(c) if !hsi => Some(c),
                Pin::Hsi(p) if hsi => Some(p),
                _ => None,
            })
        };
        census::Wiring {
            vpwr: pin(&["vpwr"], false),
            maf: pin(&["maf"], false),
            tp: pin(&["tp", "tps"], false),
            ect: pin(&["ect"], false),
            act: pin(&["act"], false),
            ego: pin(&["ego1", "ego", "hego1"], false),
            pips_per_rev: l.profile.engine.as_ref().map(|e| e.pips_per_rev),
            bp: pin(&["bp"], true),
            vss: pin(&["vss"], true),
        }
    }

    /// A lookup the cursor recorded, as a location of the program database (banked on an 8065:
    /// the bank the cursor read it in).
    fn lookup_loc(&self, bank: Option<u8>, addr: u16) -> Loc {
        let banked = self.st().cpu.bus.x65.is_some();
        loc_of(if banked && addr >= 0x2000 { bank } else { None }, addr)
    }

    /// The return addresses of the lookups of `addr` ([`census::lookup_returns`]), banked on an
    /// 8065 where the stack says.
    pub(super) fn lookup_returns(&self, addr: u16) -> Vec<crate::addr::Addr> {
        census::lookup_returns(self.program().ok(), &self.st().cursor, addr)
    }

    /// The lookups the cursor has recorded, with their counts and return addresses.
    pub(super) fn seen(&self) -> Vec<census::Seen> {
        let c = &self.st().cursor;
        let mut v: Vec<census::Seen> = c
            .tables()
            .into_iter()
            .map(|(addr, h)| census::Seen {
                kind: LookupKind::Table,
                addr: self.lookup_loc(h.bank, addr),
                cols: h.ncols,
                rows_seen: h.max_row as u16 + 1,
                word: false,
                x_signed: false,
                y_signed: None,
                count: h.count,
                returns: self.lookup_returns(addr),
            })
            .collect();
        v.extend(c.functions().into_iter().map(|(addr, h)| census::Seen {
            kind: LookupKind::Function,
            addr: self.lookup_loc(h.bank, addr),
            cols: 0,
            rows_seen: 0,
            word: h.word,
            x_signed: h.x_signed,
            y_signed: h.y_signed,
            count: h.count,
            returns: self.lookup_returns(addr),
        }));
        v
    }

    fn census_step(&mut self, step: &census::Step) -> Result<(), String> {
        let cmd = match step.clone() {
            census::Step::Ad { channel, counts } => Command::SetAd { channel, counts },
            census::Step::Pip { rpm, pips_per_rev } => Command::SetPipRpm { rpm, pips_per_rev: Some(pips_per_rev) },
            census::Step::Wave { pin, hz } => Command::SetHsiWave { pin, hz },
            census::Step::Run { seconds } => Command::Run(RunLength::Seconds(seconds)),
            census::Step::Plant(p) => Command::Plant(p),
            census::Step::Engine(mut e) => {
                // In gear on an automatic is the lever in drive: the box chooses its own gear.
                if let (Some(g), Some(gb)) = (e.gear, self.engine().and_then(|x| x.gearbox.as_ref())) {
                    if let Some(i) = gb.def.drive_position().filter(|_| g > 0) {
                        e.gear = None;
                        e.lever = Some(gb.def.lever[i].name.clone());
                    }
                }
                Command::Engine(e)
            }
            census::Step::Routine(name) => Command::Routine { source: RoutineSource::Builtin(name.into()), max_seconds: Some(1200.0) },
        };
        self.execute(cmd).map(|_| ())
    }

    /// The ledger entry defining the lookup at `l` (`table.<id>`, `function.<id>`).
    fn lookup_entry(&self, kind: LookupKind, l: Loc) -> Option<String> {
        let ledger = self.img().ledger.clone()?;
        let prog = self.program().ok()?;
        let at = |addr: u16, bank: Option<u8>| prog.loc(Addr { bank, addr }).ok() == Some(l);
        match kind {
            LookupKind::Table => ledger.tables.iter().find(|t| at(t.def.addr, t.def.bank)).map(|t| format!("table.{}", t.id)),
            LookupKind::Function => ledger.functions.iter().find(|f| at(f.def.addr, f.def.bank)).map(|f| format!("function.{}", f.id)),
        }
    }

    /// The census response, and with `heat` the read heat summed over its conditions.
    // Gate: CONSUMERS[engine] "session census on the engine" (the engine conditions need the
    // engine profile; refused without it).
    pub(super) fn census(&self, wiring: census::Wiring, names: &[String], plant: CensusPlant, heat: bool) -> Result<(Value, Option<Vec<u32>>), String> {
        let banked = self.st().cpu.bus.x65.is_some();
        let mut conds = Vec::new();
        if plant != CensusPlant::Engine {
            check(
                !banked,
                || "the bench census drives raw A/D inputs, and an 8065 reads its sensors through the external converter; use plant engine".into(),
            )?;
            let w = wiring.or(self.ledger_wiring());
            let missing = w.missing();
            check(missing.is_empty(), || format!("the census needs to know where these inputs are wired: {} (give them in wiring: A/D channels for vpwr, maf, tp, ect, act, ego; HSI pins for bp, vss)", missing.join(", ")))?;
            conds.extend(census::standard_conditions(&w));
        }
        if plant != CensusPlant::Bench {
            self.need(Capability::Engine, "census on the engine", "; use plant bench")?;
            conds.extend(census::engine_conditions());
        }
        if !names.is_empty() {
            for n in names {
                check(conds.iter().any(|c| c.name == n), || format!("no condition '{n}' for this plant (one of: {})", conds.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")))?;
            }
            conds.retain(|c| names.iter().any(|n| n == c.name));
        }
        let img = self.img();
        let (name, bytes, layout, edits) = (img.name.clone(), img.bytes.clone(), img.layout.clone(), self.st().edits.clone());
        let mut per: Vec<(&'static str, Vec<census::Seen>)> = Vec::new();
        let mut summed: Vec<u32> = Vec::new();
        let mut facts: std::collections::BTreeMap<(u8, Loc), census::CallFacts> = std::collections::BTreeMap::new();
        for c in &conds {
            let mut s = self.fresh_like();
            s.execute(Command::load_with_rate(name.clone(), bytes.clone(), layout.clone(), img.rate_override))?;
            for e in &edits {
                s.execute(Command::PokeCal { addr: e.addr, bytes: e.new.clone() })?;
            }
            if heat {
                s.execute(Command::TrackReads { on: true })?;
            }
            for step in &c.setup {
                s.census_step(step)?;
            }
            let before: std::collections::BTreeMap<(u8, Loc), u64> = s.seen().into_iter().map(|x| ((x.kind as u8, x.addr), x.count)).collect();
            for step in &c.counted {
                s.census_step(step)?;
            }
            let read: Vec<census::Seen> = s
                .seen()
                .into_iter()
                .filter_map(|x| {
                    let delta = x.count.saturating_sub(before.get(&(x.kind as u8, x.addr)).copied().unwrap_or(0));
                    (delta > 0).then_some(census::Seen { count: delta, ..x })
                })
                .collect();
            for x in &read {
                let key = (if x.kind == LookupKind::Table { 0 } else { 1 }, x.addr);
                if facts.contains_key(&key) {
                    continue;
                }
                if let Ok(d) = s.lookup_details(addr_of(x.addr), Some(x.kind)) {
                    let mut f = census::CallFacts::default();
                    for call in &d.calls {
                        f.stubs.extend(call.target);
                        f.stores.extend(call.stores.iter().map(|st| st.addr));
                    }
                    for v in [&mut f.stubs, &mut f.stores] {
                        v.sort_unstable();
                        v.dedup();
                    }
                    facts.insert(key, f);
                }
            }
            per.push((c.name, read));
            if let Some(h) = s.read_heat.as_deref().filter(|_| heat) {
                if summed.is_empty() {
                    summed = vec![0; h.len()];
                }
                for (a, b) in summed.iter_mut().zip(h) {
                    *a = a.saturating_add(*b);
                }
            }
        }
        let prog = self.program()?;
        let entry = |k: LookupKind, a: Loc| self.lookup_entry(k, a);
        let (rows, rules) = census::rows(prog, &self.st().cpu.bus, &per, &facts, entry);
        let hexl = |v: &[u16]| Value::List(v.iter().map(|&a| hex(a)).collect());
        let at = |l: Loc| Value::from(prog.addr(l).to_string());
        let list: Vec<Value> = rows
            .iter()
            .map(|r| {
                map([
                    ("addr", r.addr.map_or(Value::Null, at)),
                    ("kind", r.kind.name().into()),
                    ("dims", r.dims.clone().into()),
                    ("entry", r.entry.clone().into()),
                    ("read", r.read.into()),
                    ("conditions", Value::List(r.conditions.iter().map(|&c| c.into()).collect())),
                    ("returns", Value::List(r.returns.iter().map(|a| a.to_string().into()).collect())),
                    ("stubs", hexl(&r.stubs)),
                    ("region", r.region.clone().into()),
                    ("count", r.count.into()),
                    ("stores", hexl(&r.stores)),
                    ("call_sites", Value::List(r.call_sites.iter().map(|&l| at(l)).collect())),
                    ("reason", r.reason.clone().into()),
                ])
            })
            .collect();
        let read_n = rows.iter().filter(|r| r.read).count();
        let gated_n = rows.iter().filter(|r| !r.read && r.addr.is_some()).count();
        let unknown_n = rows.iter().filter(|r| r.addr.is_none()).count();
        let heat_bytes = summed.iter().filter(|&&h| h > 0).count();
        let v = map([
            ("strategy", img.identity.key().to_string().into()),
            ("plant", plant.name().into()),
            ("heat_bytes", if heat { heat_bytes.into() } else { Value::Null }),
            ("conditions", Value::List(conds.iter().map(|c| c.name.into()).collect())),
            ("read", read_n.into()),
            ("gated", gated_n.into()),
            ("gated_unknown_address", unknown_n.into()),
            (
                "rules",
                Value::List(rules.iter().map(|r| map([("rule", r.rule.name().into()), ("stub", at(r.stub)), ("matches", r.matches.into()), ("mismatches", r.mismatches.into()), ("used", r.verified().into())])).collect()),
            ),
            ("rows", Value::List(list)),
            ("tsv", census::tsv(prog, &rows).into()),
        ]);
        Ok((v, heat.then_some(summed)))
    }

    /// A fresh session that matches this image as this one does: its registry, or (a front end
    /// that found the ledger itself) the verified ledger alone, or none.
    fn fresh_like(&self) -> Session {
        match (&self.registry, self.loaded.as_ref().and_then(|l| l.image.ledger.clone())) {
            (Some(r), _) => Session::with_registry(r.clone()),
            (None, Some(l)) => Session::with_registry(Registry::from_ledgers(vec![StrategyLedger::clone(&l)])),
            (None, None) => Session::new(),
        }
    }

    /// A copy of the loaded image in a fresh session, with this session's calibration edits: what
    /// a front end runs a census in on another thread (the user's machine keeps running).
    pub fn census_copy(&self) -> Result<Session, String> {
        let img = self.loaded.as_ref().map(|l| &l.image).ok_or(NO_IMAGE)?;
        let mut s = self.fresh_like();
        s.execute(Command::load_with_rate(img.path.clone(), img.bytes.clone(), img.layout.clone(), img.rate_override))?;
        for e in &self.st().edits {
            s.execute(Command::PokeCal { addr: e.addr, bytes: e.new.clone() })?;
        }
        Ok(s)
    }

    /// Adds read heat counted elsewhere on this image (a census's conditions, keyed as the tap
    /// keys locations) to the session's, turning read heat on when it was off.
    pub fn add_read_heat(&mut self, h: &[u32]) {
        self.add_heat(h);
    }

    /// Adds a census's summed read heat to the session's (turning read heat on when it was off).
    pub(super) fn add_heat(&mut self, h: &[u32]) {
        if h.is_empty() {
            return;
        }
        let heat = self.read_heat.get_or_insert_with(|| vec![0; h.len()].into_boxed_slice());
        if heat.len() == h.len() {
            for (a, b) in heat.iter_mut().zip(h) {
                *a = a.saturating_add(*b);
            }
        }
    }

    // -------------------------------------------------------------------------- probes

    /// Parses the watch expressions (refusing a bad one before anything runs).
    fn watches(&self, watch: &[String]) -> Result<Vec<Expr>, String> {
        check(!watch.is_empty(), || "give at least one watch expression".into())?;
        let es: Vec<Expr> = watch.iter().map(|w| Expr::parse(w).map_err(|e| format!("watch '{w}': {e}"))).collect::<Result<_, _>>()?;
        let ledger = self.img().ledger.clone();
        for e in &es {
            e.eval(&self.st().cpu, ledger.as_deref()).map_err(|err| format!("watch '{}': {err}", e.text))?;
        }
        Ok(es)
    }

    fn eval_all(&self, es: &[Expr]) -> Vec<f64> {
        let ledger = self.img().ledger.clone();
        es.iter().map(|e| e.eval(&self.st().cpu, ledger.as_deref()).unwrap_or(f64::NAN)).collect()
    }

    pub(super) fn probe(&mut self, change: Vec<Command>, watch: &[String], seconds: f64) -> Response {
        check(seconds.is_finite() && seconds > 0.0 && seconds <= MAX_RUN_SECONDS, || format!("seconds must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
        check(!change.is_empty(), || "give at least one change command".into())?;
        for c in &change {
            check(
                matches!(c, Command::PokeCal { .. } | Command::SetAd { .. } | Command::SetExt { .. } | Command::SetHsi { .. } | Command::SetPipRpm { .. } | Command::SetHsiWave { .. } | Command::SetHsiPulse { .. } | Command::WriteRam { .. } | Command::Engine(_)),
                || format!("a probe changes inputs, RAM or calibration, not '{}'", c.name()),
            )?;
        }
        let es = self.watches(watch)?;
        let base = self.st().clone();
        let executed = self.executed.clone();
        let result = (|| {
            self.advance_seconds(seconds);
            let a = self.eval_all(&es);
            *self.st_mut() = base.clone();
            for c in change {
                self.dispatch(c)?;
            }
            self.advance_seconds(seconds);
            let b = self.eval_all(&es);
            Ok::<_, String>((a, b))
        })();
        // Left as it was, whatever happened.
        *self.st_mut() = base;
        self.executed = executed;
        let (a, b) = result?;
        let rows: Vec<Value> = es
            .iter()
            .zip(a.iter().zip(&b))
            .map(|(e, (&x, &y))| map([("expr", e.text.clone().into()), ("base", x.into()), ("changed", y.into()), ("delta", (y - x).into())]))
            .collect();
        Ok(map([("seconds", seconds.into()), ("watch", Value::List(rows))]))
    }

    pub(super) fn sweep(&mut self, channel: u8, from: u16, to: u16, steps: u16, watch: &[String], seconds: f64) -> Response {
        check(channel < 16 && from <= 1023 && to <= 1023, || "channel 0-15, counts 0-1023".into())?;
        check((2..=64).contains(&steps), || "steps must be 2-64".into())?;
        check(seconds.is_finite() && seconds > 0.0 && seconds <= 60.0, || "seconds must be more than 0 and at most 60 per step".into())?;
        let es = self.watches(watch)?;
        let base = self.st().clone();
        let executed = self.executed.clone();
        let mut xs = Vec::new();
        let mut ys: Vec<Vec<f64>> = vec![Vec::new(); es.len()];
        let mut err = None;
        for i in 0..steps {
            let x = (from as f64 + (to as f64 - from as f64) * i as f64 / (steps - 1) as f64).round() as u16;
            *self.st_mut() = base.clone();
            if let Err(e) = self.set_ad(channel, x) {
                err = Some(e);
                break;
            }
            self.advance_seconds(seconds);
            xs.push(x as f64);
            for (k, v) in self.eval_all(&es).into_iter().enumerate() {
                ys[k].push(v);
            }
        }
        *self.st_mut() = base;
        self.executed = executed;
        if let Some(e) = err {
            return Err(e);
        }
        let fits: Vec<Value> = es
            .iter()
            .zip(&ys)
            .map(|(e, y)| {
                let (slope, intercept, worst) = linear_fit(&xs, y);
                map([
                    ("expr", e.text.clone().into()),
                    ("values", Value::List(y.iter().map(|&v| v.into()).collect())),
                    ("slope", slope.into()),
                    ("intercept", intercept.into()),
                    ("max_residual", worst.into()),
                ])
            })
            .collect();
        Ok(map([("channel", channel.into()), ("counts", Value::List(xs.iter().map(|&x| (x as i64).into()).collect())), ("fits", Value::List(fits))]))
    }

    /// The curves whose lookup result the code stores at RAM `mem`: a writer of `mem` (program
    /// database) after a lookup call in its block or the block before, and the curve the run
    /// recorded for that call (INFERENCE from the code, FACT for the run's call).
    fn normaliser_of(&self, mem: u16) -> Vec<u16> {
        let Ok(prog) = self.program() else { return Vec::new() };
        let writers: Vec<&crate::program::Xref> = prog.xrefs_to(mem as Loc, 1).iter().filter(|x| x.kind == crate::program::XrefKind::Write).collect();
        if writers.is_empty() {
            return Vec::new();
        }
        // Each curve's return addresses, banked where the stack says (an 8065's `pushp` entries
        // leave them under a PSW image).
        let returns: Vec<(u16, Vec<Addr>)> = self.st().cursor.functions().into_iter().map(|(f, _)| (f, self.lookup_returns(f))).collect();
        let mut out = Vec::new();
        for x in writers {
            let Some(b) = prog.block_at(x.from) else { continue };
            // The block before: the one that ends where it starts, or that goes on to it from below
            // past a call's inline arguments (an 8065's `call 271d` with four argument bytes).
            let lo = prog.blocks.iter().filter(|p| p.end == b.start || (p.start < b.start && p.succs.contains(&b.start))).map(|p| p.start).max().unwrap_or(b.start);
            let call = prog.calls.iter().rfind(|c| c.lookup.is_some() && c.site >= lo && c.site < x.from);
            if let Some(c) = call {
                let rets = [addr_of(c.return_to()), addr_of(c.site + c.len as Loc)];
                let bank = prog.addr(c.site).bank;
                let ours = |r: &Addr| rets.contains(&r.addr) && (r.bank.is_none() || bank.is_none() || r.bank == bank);
                for &(f, _) in returns.iter().filter(|(_, rs)| rs.iter().any(ours)) {
                    if !out.contains(&f) {
                        out.push(f);
                    }
                }
            }
        }
        out
    }

    pub(super) fn axis(&self, at: Addr) -> Response {
        let st = self.st();
        let addr = at.addr;
        let hit = st.cursor.get(addr).ok_or_else(|| format!("table {at} has not been read since the load (run the strategy first)"))?;
        if let (Some(want), Some(got)) = (at.bank, hit.bank) {
            check(want == got, || format!("the table the run read at 0x{addr:04X} is in bank {got}, not bank {want}"))?;
        }
        let bank = hit.bank;
        let d = self.lookup_details(addr, Some(LookupKind::Table))?;
        let ledger = self.img().ledger.clone();
        let def = ledger.as_ref().and_then(|l| l.tables.iter().find(|t| t.def.addr == addr && (t.def.bank == bank || bank.is_none())));
        let nrows = def.map_or(hit.max_row as usize + 1, |t| t.def.nrows());
        let ncols = hit.ncols as usize;
        let curve_at = |f: u16| -> Addr { Addr { bank: st.cursor.get_fn(f).and_then(|h| h.bank).or(bank), addr: f } };
        let mut axes = Vec::new();
        for (what, n, pos) in [("row", nrows, hit.row), ("column", ncols, hit.col)] {
            // The curves the position may come from: the argument's source, what it copies, or the
            // curves whose result the code stores in the RAM word it is read from.
            let mut candidates: Vec<u16> = Vec::new();
            for a in d.calls.iter().flat_map(|c| c.args.iter()).filter(|a| a.what == what) {
                for src in [a.via.as_ref(), Some(&a.source)].into_iter().flatten() {
                    match src {
                        details::Source::Call { lookup: Some((LookupKind::Function, f)), .. } => candidates.push(*f),
                        details::Source::Memory { addr, .. } => candidates.extend(self.normaliser_of(*addr)),
                        _ => {}
                    }
                }
            }
            candidates.dedup();
            // The one whose output now is the table's position (both read in the same run).
            let now = |f: u16| -> Option<f64> {
                let h = st.cursor.get_fn(f)?;
                let w = if h.word { Width::Word } else { Width::Byte };
                let pts = tables::read_function(&st.cpu.bus, curve_at(f), w, h.x_signed, h.y_signed.unwrap_or(false));
                let x = if h.x_signed { if h.word { h.input as i16 as f64 } else { h.input as i8 as f64 } } else { h.input as f64 };
                Some(interp(&pts, x))
            };
            let dist = |f: u16| now(f).map_or(f64::MAX, |y| (y / 256.0 - pos).abs().min((y - pos).abs()));
            let best = candidates.iter().copied().min_by(|&a, &b| dist(a).total_cmp(&dist(b)));
            // Ambiguous when another candidate gives the same position now (within 1/256): the run
            // cannot tell them apart, and a probe of either curve would.
            let ambiguous = best.is_some_and(|b| candidates.iter().any(|&c| c != b && (dist(c) - dist(b)).abs() < 1.0 / 256.0));
            let Some(f) = best else {
                axes.push(map([("axis", what.into()), ("normaliser", Value::Null), ("position", pos.into())]));
                continue;
            };
            let fa = curve_at(f);
            let fdef = ledger.as_ref().and_then(|l| l.functions.iter().find(|x| x.def.addr == f && (x.def.bank == fa.bank || fa.bank.is_none())));
            let fh = st.cursor.get_fn(f);
            let (word, xs, ys) = match (fh, fdef) {
                (Some(h), _) => (h.word, h.x_signed, h.y_signed.unwrap_or(false)),
                (None, Some(e)) => (e.def.width == Width::Word, e.def.x_signed, e.def.y_signed),
                (None, None) => (false, false, false),
            };
            let pts = tables::read_function(&st.cpu.bus, fa, if word { Width::Word } else { Width::Byte }, xs, ys);
            // Whole rows are at Y = k × scale: 256 when the curve's outputs are 8.8 positions
            // (they run past the table's size), else 1. The run's position checks it.
            let ymax = pts.iter().map(|p| p.1.abs()).fold(0.0, f64::max);
            let scale = if ymax > (n as f64 + 1.0) * 4.0 { 256.0 } else { 1.0 };
            let y_now = fh.map(|h| interp(&pts, if xs { if word { h.input as i16 as f64 } else { h.input as i8 as f64 } } else { h.input as f64 }));
            let breaks: Vec<Option<f64>> = (0..n).map(|k| invert(&pts, k as f64 * scale)).collect();
            let x_scale = fdef.map(|e| e.def.x_scale);
            axes.push(map([
                ("axis", what.into()),
                ("normaliser", fa.to_string().into()),
                ("candidates", Value::List(candidates.iter().map(|&c| curve_at(c).to_string().into()).collect())),
                ("ambiguous", ambiguous.into()),
                ("entry", fdef.map(|e| format!("function.{}", e.id)).into()),
                ("y_per_index", scale.into()),
                ("position", pos.into()),
                ("normaliser_now", y_now.map(|y| y / scale).into()),
                ("breakpoints_raw", Value::List(breaks.iter().map(|b| (*b).into()).collect())),
                ("breakpoints", x_scale.map_or(Value::Null, |k| Value::List(breaks.iter().map(|b| b.map(|x| x * k).into()).collect()))),
            ]));
        }
        Ok(map([("addr", Addr { bank, addr }.to_string().into()), ("rows", nrows.into()), ("cols", ncols.into()), ("axes", Value::List(axes))]))
    }
}

/// A least-squares line through (xs, ys): slope, intercept and the largest residual.
fn linear_fit(xs: &[f64], ys: &[f64]) -> (f64, f64, f64) {
    let n = xs.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    let sxy: f64 = xs.iter().zip(ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let slope = if sxx == 0.0 { 0.0 } else { sxy / sxx };
    let intercept = my - slope * mx;
    let worst = xs.iter().zip(ys).map(|(x, y)| (y - (slope * x + intercept)).abs()).fold(0.0, f64::max);
    (slope, intercept, worst)
}

/// A curve's Y at `x` (points X ascending), held at the ends.
fn interp(pts: &[(f64, f64)], x: f64) -> f64 {
    match pts.iter().position(|p| p.0 >= x) {
        Some(0) => pts[0].1,
        Some(i) => {
            let (a, b) = (pts[i - 1], pts[i]);
            if b.0 == a.0 { b.1 } else { a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0) }
        }
        None => pts.last().map_or(0.0, |p| p.1),
    }
}

/// The X where a curve (points X ascending) passes through `y` on a sloping segment: where it
/// leaves a flat run at `y`, not where the run starts (a normaliser held at 0 up to 500 RPM
/// gives 500 for row 0).
fn invert(pts: &[(f64, f64)], y: f64) -> Option<f64> {
    pts.windows(2).find_map(|w| {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        let between = (y0 <= y && y <= y1) || (y1 <= y && y <= y0);
        (between && y1 != y0).then(|| x0 + (x1 - x0) * (y - y0) / (y1 - y0))
    })
}
