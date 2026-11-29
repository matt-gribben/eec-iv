//! The fault commands (faults plan F1): `fault_add`, `fault_clear`, `faults` and
//! `fault_targets`. The faults are the runtime's ([`State::faults`]); every front end adds and
//! clears them here, through the one validator ([`FaultSet::add`]).

use super::*;
use crate::faults::{input_name, Clear, Fault, FaultError, FaultSpec, TargetMap};
use crate::ledger::{AnalogIn, WireLevel};

impl Session {
    /// What can be faulted on the loaded machine, under its ledger; none without an image.
    // Gate: CONSUMERS[faults] "session fault_targets".
    pub fn fault_target_map(&self) -> Option<TargetMap> {
        self.loaded.as_ref()?;
        Some(self.fault_map())
    }

    /// What can be faulted on the loaded machine, under its ledger.
    fn fault_map(&self) -> TargetMap {
        let ledger = self.img().ledger.as_deref();
        let x65 = self.st().cpu.bus.x65.is_some();
        TargetMap::new(ledger, x65, x65)
    }

    /// Session seconds of session states `at`.
    fn fault_s(&self, at: u64) -> f64 {
        at as f64 / self.st().cpu.states_per_second() as f64
    }

    /// The `fault_add` command: checks the fault, adds it and installs it on the machine.
    pub(super) fn fault_add(&mut self, spec: &FaultSpec) -> Result<Value, SessionError> {
        let f = self.add_fault_spec(spec)?;
        Ok(self.fault_value(&f))
    }

    /// Checks `spec`, adds it and installs it on the machine (the `fault_add` command and a
    /// routine's `fault` line).
    // Gate: CONSUMERS[faults] "session fault_add".
    pub(super) fn add_fault_spec(&mut self, spec: &FaultSpec) -> Result<Fault, SessionError> {
        let targets = self.fault_map();
        let sps = self.st().cpu.states_per_second() as f64;
        let st = self.st_mut();
        let now = st.session_states();
        let id = st.faults.add(&targets, spec, now, sps).map_err(SessionError::Fault)?;
        crate::runtime::install_faults(st);
        Ok(self.st().faults.faults().iter().find(|f| f.id == id).expect("just added").clone())
    }

    /// The `fault_clear` command: the ids cleared.
    pub(super) fn fault_clear(&mut self, which: &Clear) -> Value {
        let gone = self.clear_fault_ids(which);
        map([("cleared", Value::List(gone.into_iter().map(Value::from).collect()))])
    }

    /// Clears the faults `which` names and installs what is left; their ids.
    pub(super) fn clear_fault_ids(&mut self, which: &Clear) -> Vec<crate::faults::FaultId> {
        let targets = self.fault_map();
        let st = self.st_mut();
        let gone = st.faults.clear(&targets, which);
        crate::runtime::install_faults(st);
        gone
    }

    /// The `faults` command: each fault with where it is in its window, and what the module has
    /// stored (its ledger's code table, under the `obd` capability). Pending codes are read as a
    /// tool reads them, with `scan` mode 07.
    // Gate: CONSUMERS[obd] "session faults".
    pub(super) fn faults_value(&self) -> Value {
        let list = self.st().faults.faults().iter().map(|f| self.fault_value(f)).collect();
        let mut out = vec![("faults", Value::List(list))];
        if let Some(codes) = self.stored_codes() {
            let codes = codes.into_iter().map(|c| Value::from(c.code)).collect();
            out.push(("stored", Value::List(codes)));
        }
        Value::Map(out.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    /// The active faults, each with the code its signal's ledger `expect` gives for its kind.
    // Gate: CONSUMERS[faults] "session fault codes".
    pub(super) fn active_fault_codes(&self) -> Vec<(String, Option<String>)> {
        let tm = self.fault_map();
        let now = self.st().session_states();
        self.st()
            .faults
            .faults()
            .iter()
            .filter(|f| f.state(now) == crate::faults::FaultState::Active)
            .map(|f| {
                let expect = tm.targets.iter().find(|t| t.name == f.target).and_then(|t| t.wiring.as_ref()?.expect.as_ref());
                let code = expect.and_then(|e| match f.kind {
                    crate::faults::FaultKind::Open => e.open.clone(),
                    crate::faults::FaultKind::ShortGround => e.short_ground.clone(),
                    crate::faults::FaultKind::ShortVref => e.short_vref.clone(),
                    crate::faults::FaultKind::Counts(_) => None,
                });
                (format!("{} {}", f.target, f.kind.name()), code)
            })
            .collect()
    }

    fn fault_value(&self, f: &Fault) -> Value {
        let now = self.st().session_states();
        let mut m = vec![
            ("id", Value::from(f.id)),
            ("target", f.target.clone().into()),
            ("pin", input_name(f.input).into()),
            ("kind", f.kind.name().into()),
            ("counts", Value::from(f.counts)),
            ("from_s", Value::Num(self.fault_s(f.from))),
            ("state", f.state(now).name().into()),
        ];
        if let Some(u) = f.until {
            m.push(("until_s", Value::Num(self.fault_s(u))));
        }
        if let Some((label, src)) = &f.level {
            m.push(("level_label", label.as_str().into()));
            m.push(("level_src", src.clone().into()));
        }
        if let Some(l) = &f.label {
            m.push(("label", l.clone().into()));
        }
        Value::Map(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    /// The `fault_targets` command: the machine's named analogue inputs, with their wiring where
    /// the ledger gives it, and its raw inputs.
    // Gate: CONSUMERS[faults] "session fault_targets".
    pub(super) fn fault_targets(&self) -> Value {
        let tm = self.fault_map();
        let level = |l: &Option<WireLevel>| match l {
            Some(l) => map([("counts", Value::from(l.counts)), ("label", l.label.as_str().into()), ("src", l.src.clone().into())]),
            None => Value::Null,
        };
        let targets = tm
            .targets
            .iter()
            .map(|t| {
                let mut m = vec![
                    ("name", Value::from(t.name.clone())),
                    ("aliases", Value::List(t.aliases.iter().cloned().map(Value::from).collect())),
                    ("pin", input_name(t.input).into()),
                    ("max_counts", Value::from(t.input.max_counts())),
                ];
                if let Some(w) = &t.wiring {
                    m.push(("class", w.class.name().into()));
                    m.push(("class_label", w.class_label.as_str().into()));
                    m.push(("open", level(&w.open)));
                    m.push(("short_ground", level(&w.short_ground)));
                    m.push(("short_vref", level(&w.short_vref)));
                    if let Some(e) = &w.expect {
                        let code = |c: &Option<String>| c.clone().map_or(Value::Null, Value::from);
                        m.push(("expect", map([("open", code(&e.open)), ("short_ground", code(&e.short_ground)), ("short_vref", code(&e.short_vref)), ("label", e.label.as_str().into()), ("src", e.src.clone().into())])));
                    }
                }
                Value::Map(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
            })
            .collect();
        let raw: Vec<Value> = (0..tm.ad_channels as usize).map(|n| input_name(AnalogIn::Ad(n)).into()).chain((0..tm.ext_channels as usize).map(|n| input_name(AnalogIn::Ext(n)).into())).collect();
        map([("targets", Value::List(targets)), ("raw", Value::List(raw))])
    }
}

impl From<FaultError> for SessionError {
    fn from(e: FaultError) -> SessionError {
        SessionError::Fault(e)
    }
}
