//! Helpers the commands share: calibration writes, key releases, the phase and engine
//! values, and the engine settings every front end applies.

use super::*;

// ------------------------------------------------------------------------------ helpers

/// Whether the strategy searched the defined function `f` as the definition describes it: the
/// same width and input sign, and the same output sign where the search's sign bit is known.
/// The function counterpart of [`tables::confirmed`].
pub(super) fn function_confirmed(f: &tables::FuncDef, h: &tables::FuncHit) -> bool {
    h.word == (f.width == Width::Word) && h.x_signed == f.x_signed && h.y_signed.is_none_or(|y| y == f.y_signed)
}

/// Writes ROM bytes directly, in `at`'s bank (the bus ignores the strategy's ROM writes; the
/// tool may edit). Every caller writes bytes it checked against the image (an edit, its undo, a
/// host patch over image bytes), so a refusal is a bug in the caller.
pub(super) fn write_rom(cpu: &mut Cpu, at: Addr, bytes: &[u8]) {
    if let Err(e) = cpu.bus.write_rom_at(at, bytes) {
        panic!("a ROM write the image was checked to hold: {e}");
    }
}

/// The group number the next action's edits take (one more than the newest edit's).
pub(super) fn next_group(edits: &[CalEdit]) -> u32 {
    edits.last().map_or(0, |e| e.group + 1)
}

/// How many actions (groups) the edit record holds; a group's edits are adjacent.
pub(super) fn edit_groups(edits: &[CalEdit]) -> usize {
    edits.windows(2).filter(|w| w[0].group != w[1].group).count() + usize::from(!edits.is_empty())
}

/// Writes `bytes` at `at` as an edit of `group` and records it; returns the bytes it replaced.
pub(super) fn record_edit(st: &mut State, at: Addr, bytes: Vec<u8>, group: u32) -> Vec<u8> {
    let old: Vec<u8> = (0..bytes.len()).map(|i| st.cpu.bus.rom_at(at.offset(i as u16))).collect();
    write_rom(&mut st.cpu, at, &bytes);
    st.edits.push(CalEdit { addr: at, old: old.clone(), new: bytes, group });
    old
}

/// An address with the 8065 boot bank written as no bank, so the two spellings of one byte
/// compare equal (the host patches and the export name the boot bank so).
pub(super) fn byte_key(at: Addr) -> (Option<u8>, u16) {
    (at.bank.filter(|&b| b != crate::image::BOOT_BANK), at.addr)
}

/// A `key` command's release fields as a [`Release`]. START needs exactly one (none is left to
/// [`power::apply_key`], whose refusal every host shares); the other positions take none.
pub(super) fn key_release(position: KeyPosition, hold_s: Option<f64>, hold: bool, release: bool, until: bool, max_s: Option<f64>) -> Result<Release, String> {
    let given = hold_s.is_some() as u8 + hold as u8 + release as u8 + until as u8;
    if position != KeyPosition::Start {
        check(given == 0 && max_s.is_none(), || format!("key: hold_s, hold, release, until and max_s go with start, not {}", position.name()))?;
        return Ok(Release::None);
    }
    check(given <= 1, || "key: give one of hold_s, hold, release or until".into())?;
    check(max_s.is_none() || release || until, || "key: max_s goes with release or until".into())?;
    let max_s = max_s.unwrap_or(DEFAULT_START_MAX_S);
    check(max_s.is_finite() && max_s > 0.0 && max_s <= MAX_RUN_SECONDS, || format!("key: max_s must be more than 0 and at most {MAX_RUN_SECONDS}"))?;
    Ok(match (hold_s, hold, release || until) {
        (Some(s), _, _) => Release::For(s),
        (_, true, _) => Release::Held,
        (_, _, true) => Release::Running { max_s },
        _ => Release::None,
    })
}

/// One phase change as responses show it: `{t, phase}`, `t` in emulated seconds at `sps` states
/// per second.
pub(super) fn transition(state: u64, p: StartPhase, sps: u64) -> Value {
    map([("t", (state as f64 / sps as f64).into()), ("phase", p.name().into())])
}

/// A phase reading as the `phase` command shows it.
pub(super) fn phase_value(r: &PhaseReadout) -> Value {
    let opt_i = |v: Option<i8>| v.map_or(Value::Null, Value::from);
    let closed = r.closed_loop.as_ref().map_or(Value::Null, |g| {
        let band = match g.band {
            phase::TempBand::Hot => "hot",
            phase::TempBand::Mid => "mid",
            phase::TempBand::Cold => "cold",
        };
        let chain = g.chain.iter().map(|(reason, ok)| map([("reason", reason.name().into()), ("ok", (*ok).into())])).collect();
        map([
            ("band", band.into()),
            ("atmr1", g.atmr1.into()),
            ("atmr1_need", g.atmr1_need.into()),
            ("atmr2", g.atmr2.into()),
            ("atmr2_need", g.atmr2_need.into()),
            ("timers_met", g.timers_met.into()),
            ("ego_switches", g.ego_switches.into()),
            ("ego_need", g.ego_need.into()),
            ("chain", Value::List(chain)),
        ])
    });
    map([
        ("phase", r.phase.name().into()),
        ("source", r.source.name().into()),
        ("estimated", (r.source != phase::PhaseSource::Strategy).into()),
        ("key", r.key.name().into()),
        ("module_on", r.module_on.into()),
        ("starter", r.key.starter().into()),
        ("region", r.region.map(|g| g.name()).into()),
        ("open_reason", r.open_reason.map(|o| o.name()).into()),
        ("open_operands", r.open_operands.map_or(Value::Null, |(a, b)| map([("a", a.into()), ("b", b.into())]))),
        ("pump_on", r.pump_on.into()),
        ("prime_left_s", r.prime_left_s.into()),
        ("after_start_left_s", r.after_start_left_s.into()),
        ("closed_loop", closed),
        ("iscflg", opt_i(r.isc_mode)),
        ("start_ect_f", r.start_ect_f.into()),
        ("putmr_s", r.putmr_s.into()),
        ("tslpip_s", r.tslpip_s.into()),
        ("atmr1", r.atmr1.into()),
        ("atmr2", r.atmr2.into()),
        ("apt", opt_i(r.apt)),
        ("egosss", r.egosss.into()),
        ("wrmego", r.wrmego.into()),
        ("chkair", r.chkair.into()),
        ("fmem", r.fmem.into()),
        ("warm_up_cycle_counted", r.warm_up_cycle_counted.into()),
        ("kam_error", r.kam_error.into()),
    ])
}

/// The ignition as the session reports it: what it is and why, what the module asked for
/// (`commanded_adv`, the dashboard's spark_adv; A9L's Saftot) against what it decoded and fired, and every model parameter
/// with its label. Parameters labelled UNKNOWN are defaults, not measurements; `defaults` lists
/// them. `unscoped` lists those a source states but no scope has checked yet.
pub(super) fn ignition_status(e: &EngineSim, commanded: Option<f64>) -> Value {
    let st = e.ignition_status();
    let src = e.ignition_source();
    let g = &e.cfg.geometry;
    let params: Vec<Value> = st
        .params
        .iter()
        .map(|p| map([("name", p.name.into()), ("value", p.value.into()), ("label", p.label.into()), ("source", p.source.into())]))
        .collect();
    let defaults: Vec<Value> = st.params.iter().filter(|p| p.label.starts_with("UNKNOWN")).map(|p| p.name.into()).collect();
    let unscoped: Vec<Value> = st.params.iter().filter(|p| p.label == crate::ignition::UNSCOPED).map(|p| p.name.into()).collect();
    // `selector` is the selector byte as read, absent when the profile has no selector;
    // `hphidres` is GUFB's name for it, kept for readers of that key.
    let selector_id = e.ignition_selector_id();
    let mut v: Vec<(&str, Value)> = vec![("kind", st.kind.name().into()), ("choice", e.ctl.ignition.name().into()), ("from_calibration", src.from_calibration.into())];
    if selector_id.is_some() {
        v.push(("selector", src.selector.into()));
    }
    if selector_id == Some("hphidres") {
        v.push(("hphidres", src.selector.into()));
    }
    v.extend([
        ("pipsc", src.pipsc.into()),
        ("pipsc_ignored", src.pipsc_ignored.into()),
        ("cylinders", g.cylinders().into()),
        ("pips_per_rev", g.pips_per_rev().into()),
        ("firing_order", g.firing_order.clone().into()),
        ("spark_only", (g.cylinders() as usize != e.fuelled_cylinders()).into()),
        ("synced", st.synced.into()),
        ("los", st.los.into()),
        ("saw_us", st.saw_us.into()),
        ("commanded_adv", commanded.into()),
        ("decoded_adv", st.decoded_adv.into()),
        ("fired_adv", st.fired_adv.into()),
        ("landed_adv", e.out.spark_landed.into()),
        ("msd", st.msd.into()),
        ("msd_enabled", st.msd_enabled.into()),
        ("bad_reads", st.bad_reads.into()),
        ("rejects", st.rejects.into()),
        ("missing", st.missing.into()),
        ("coil_fires", st.coil_fires.into()),
        ("coil_pins", st.coil_pins.into()),
        ("los_fires", st.los_fires.into()),
        ("misses", st.misses.into()),
        ("idm_pulses", st.idm_pulses.into()),
        ("cto_pulses", st.cto_pulses.into()),
        ("spark_out_open", e.ctl.faults.spark_out_open.into()),
        ("coil_open", e.ctl.faults.coil_open.into()),
        ("defaults", Value::List(defaults)),
        ("unscoped", Value::List(unscoped)),
        ("params", Value::List(params)),
    ]);
    map_vec(v)
}

/// Checks `s` and applies it to the engine: the one place an engine command takes effect, for
/// the session's `engine` command and the UI alike. Every value is checked before any is
/// written, so a refused command changes nothing. `cpu` is the calibration that `coil_open` is
/// checked against (the coils of the ignition this command leaves the engine with).
pub fn apply_engine_settings(e: &mut EngineSim, cpu: &Cpu, s: &EngineSettings) -> Result<(), String> {
    // The ranges routine steps are held to as well (`engine::Control`).
    for (v, c) in [
        (s.rpm, Control::Rpm),
        (s.throttle, Control::Throttle),
        (s.brake, Control::Brake),
        (s.mph, Control::Mph),
        (s.ambient, Control::Ambient),
        (s.temperature, Control::Temperature),
        (s.warmup_rate, Control::WarmupRate),
    ] {
        if let Some(x) = v {
            c.check(x)?;
        }
    }
    for (name, v) in [("coolant", s.coolant), ("intake_air", s.intake_air)] {
        if let Some(x) = v {
            // The temperature range, under its own name.
            Control::Temperature.check(x).map_err(|err| err.replacen("temperature", name, 1))?;
        }
    }
    if let Some(g) = s.gear {
        let n = e.cfg.gear_count();
        check(e.gearbox.is_none() || g == 0, || "gear: the car has an automatic; use lever".to_string())?;
        check(g <= n, || format!("gear must be 0 (neutral) to {n}: {}", crate::routine::gear_limit(n)))?;
    }
    let lever = match &s.lever {
        Some(name) => Some(lever_index(e, name)?),
        None => None,
    };
    if s.hold_speed == Some(true) {
        check(e.gearbox.is_some(), || "hold_speed: the car has no automatic (hold the rpm instead)".to_string())?;
    }
    if let Some(r) = s.launch_rpm {
        check(r == 0.0 || (r.is_finite() && (1000.0..=e.cfg.max_rpm).contains(&r)), || format!("launch_rpm must be 0 (off) or 1000 to {:.0} (the engine's ceiling), not {r}", e.cfg.max_rpm))?;
        check(r == 0.0 || e.gearbox.is_none(), || "launch_rpm: the car has an automatic; a launch slips a manual's clutch".to_string())?;
    }
    if let Some(c) = s.coil_open {
        check(c <= 0x0F, || format!("coil_open must be 0-15 (bit n = coil n, A = bit 0), not {c}"))?;
        // Against the ignition this command leaves the engine with, on the calibration now.
        let kind = e.ignition_kind_on(s.ignition.unwrap_or(e.ctl.ignition), cpu);
        let n = kind.coils();
        let has = if n == 1 { "one coil (bit 0)".to_string() } else { format!("{n} coils (bits 0-{})", n - 1) };
        check(c >> n == 0, || format!("coil_open {c}: the {} has {has}", kind.name()))?;
    }
    // The routine's steps refuse these on an engine without the part; so does the session.
    if s.wastegate_shut == Some(true) {
        check(matches!(e.charged(), Some(crate::engine::ChargedParts::Turbo { .. })), || "wastegate_shut: this engine has no wastegate".to_string())?;
    }
    if s.cam_open == Some(true) {
        check(e.has_cam(), || "cam_open: this strategy's engine has no cam signal".to_string())?;
    }
    if s.map_open == Some(true) {
        check(e.reads_map(), || "map_open: this strategy has no MAP sensor input".to_string())?;
    }
    if s.gearbox_unplugged == Some(true) {
        check(!e.gearbox_connector().is_empty(), || "gearbox_unplugged: this strategy's ledger names no gearbox signals".to_string())?;
    }
    for (key, on) in [("runner_solenoid_held_open", s.runner_solenoid_held_open), ("runner_vacuum_hose_off", s.runner_vacuum_hose_off)] {
        if on == Some(true) {
            check(e.runner().is_some_and(|r| r.vacuum.is_some()), || format!("{key}: this engine's runners have no vacuum actuator"))?;
        }
    }
    if let Some(m) = s.mode {
        e.set_mode(m);
    }
    if let Some(r) = s.rpm {
        e.ctl.rpm = r;
    }
    if let Some(h) = s.hold {
        e.ctl.hold_rpm = h;
    }
    if let Some(p) = s.throttle {
        e.ctl.throttle = p / 100.0;
    }
    if let Some(p) = s.brake {
        e.ctl.brake = p / 100.0;
    }
    if let Some(g) = s.gear {
        e.ctl.gear = g;
    }
    if let Some(l) = lever {
        e.set_lever(l);
    }
    if let Some(h) = s.hold_speed {
        e.ctl.hold_speed = h;
    }
    if let Some(a) = s.ac {
        e.ctl.ac = a;
    }
    if let Some(a) = s.steer {
        e.ctl.steer = a;
    }
    if let Some(a) = s.od_cancel {
        e.ctl.od_cancel = a;
    }
    if let Some(r) = s.launch_rpm {
        e.ctl.launch_rpm = (r > 0.0).then_some(r);
    }
    if let Some(m) = s.mph {
        e.ctl.mph = m;
    }
    if let Some(c) = s.ambient {
        e.ctl.ambient_c = c;
    }
    if let Some(c) = s.temperature {
        e.set_temperature(c);
    }
    if let Some(c) = s.coolant {
        e.state.ect_c = c;
    }
    if let Some(c) = s.intake_air {
        e.state.act_c = c;
    }
    if let Some(r) = s.warmup_rate {
        e.ctl.warmup_rate = r;
    }
    if let Some(i) = s.ignition {
        e.ctl.ignition = i;
    }
    if let Some(o) = s.spark_out_open {
        e.ctl.faults.spark_out_open = o;
    }
    if let Some(c) = s.coil_open {
        e.ctl.faults.coil_open = c;
    }
    if let Some(w) = s.wastegate_shut {
        e.ctl.faults.wastegate_shut = w;
    }
    if let Some(m) = s.cam_open {
        e.ctl.faults.cam_open = m;
    }
    if let Some(m) = s.map_open {
        e.ctl.faults.map_open = m;
    }
    if let Some(u) = s.gearbox_unplugged {
        e.ctl.faults.gearbox_unplugged = u;
    }
    if let Some(u) = s.runner_solenoid_held_open {
        e.ctl.faults.runner_solenoid_held_open = u;
    }
    if let Some(u) = s.runner_vacuum_hose_off {
        e.ctl.faults.runner_vacuum_hose_off = u;
    }
    if let Some(p) = s.signature_pip {
        e.ctl.signature_pip = p;
    }
    Ok(())
}

/// The index of lever position `name` on the car's automatic; refused with the positions it has.
pub fn lever_index(e: &EngineSim, name: &str) -> Result<usize, String> {
    let Some(gb) = &e.gearbox else { return Err("lever: the car has no automatic".to_string()) };
    gb.def.lever_index(name).ok_or_else(|| format!("lever {name:?}: the {} has {}", gb.def.id, gb.def.lever.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(" ")))
}

/// An automatic's state for the engine status; null for a manual car.
fn gearbox_status(e: &EngineSim) -> Value {
    let Some(gb) = &e.gearbox else { return Value::Null };
    // The on/off and PWM solenoids as on or off; a pressure control is not an on/off output.
    let solenoids: Vec<(String, Value)> = gb.def.solenoids.iter().zip(&gb.solenoids).filter(|(d, _)| d.kind != crate::defs::SolenoidKind::Vfs).map(|(d, on)| (d.role.clone(), (*on).into())).collect();
    map([
        ("transmission", gb.def.id.as_str().into()),
        ("lever", gb.lever_name().into()),
        ("range", gb.range.name().into()),
        ("ratio", gb.ratio.into()),
        ("output_rpm", gb.output_rpm.into()),
        ("turbine_rpm", gb.turbine_rpm.into()),
        ("slip_rpm", (e.state.rpm - gb.turbine_rpm).into()),
        ("lockup", (gb.lock * 100.0).into()),
        ("lockup_duty", (gb.lockup_duty * 100.0).into()),
        ("tft_c", gb.tft_c.into()),
        ("solenoids", Value::Map(solenoids)),
        ("backward", gb.backward.into()),
    ])
}

/// The signals the gearbox's connector carries, each with its pin, its kind and what it does
/// unplugged.
fn gearbox_connector_status(e: &EngineSim) -> Value {
    let c = e.gearbox_connector();
    Value::List(
        c.signals
            .iter()
            .map(|s| map([("signal", s.name.as_str().into()), ("pin", s.line.pin().to_string().into()), ("kind", s.line.kind().into()), ("unplugged", s.line.open_text().into())]))
            .collect(),
    )
}

pub(super) fn engine_status(e: &EngineSim, commanded: Option<f64>) -> Value {
    let s = &e.state;
    let kind = |k: crate::defs::BoostKind| e.out.boost.filter(|b| b.kind == k);
    let (roots, turbo) = (kind(crate::defs::BoostKind::Roots), kind(crate::defs::BoostKind::Turbo));
    map([
        ("mode", mode_name(e.mode()).into()),
        ("hold", e.ctl.hold_rpm.into()),
        ("target_rpm", e.ctl.rpm.into()),
        ("throttle", (e.ctl.throttle * 100.0).into()),
        ("brake", (e.ctl.brake * 100.0).into()),
        ("ac", e.ctl.ac.into()),
        ("steer", e.ctl.steer.into()),
        ("od_cancel", e.ctl.od_cancel.into()),
        ("launch_rpm", e.ctl.launch_rpm.map_or(Value::Null, Value::from)),
        ("torque_model", e.cfg.torque_stand_in.clone().map_or_else(|| "closed-cycle model".into(), |why| format!("stand-in: {why}").into())),
        ("ac_clutch", s.ac_clutch.into()),
        ("ac_high_pressure", s.ac_high_pressure.into()),
        ("ac_head_kpa", (s.ac_head_pa / 1e3).into()),
        ("fan_on", s.fan_on.into()),
        ("runner_position", s.runner_position.into()),
        // A vacuum runner actuator's chamber and reservoir, kPa below ambient (null without one).
        ("runner_vacuum_kpa", e.runner().and_then(|r| r.vacuum).map(|_| s.runner_chamber_vac_pa / 1e3).into()),
        ("runner_reservoir_kpa", e.runner().and_then(|r| r.vacuum?.reservoir).map(|_| s.runner_reservoir_vac_pa / 1e3).into()),
        ("runner_solenoid_held_open", e.ctl.faults.runner_solenoid_held_open.into()),
        ("runner_vacuum_hose_off", e.ctl.faults.runner_vacuum_hose_off.into()),
        ("gear", e.ctl.gear.into()),
        ("ambient", e.ctl.ambient_c.into()),
        ("warmup_rate", e.ctl.warmup_rate.into()),
        ("rpm", s.rpm.into()),
        ("mph", s.mph.into()),
        ("ect_c", s.ect_c.into()),
        ("act_c", s.act_c.into()),
        ("airflow_kgh", s.airflow_kgh.into()),
        ("lambda", s.lambda.as_slice().to_vec().into()),
        ("torque_nm", s.torque_nm.into()),
        ("vbat", s.vbat.into()),
        ("stalled", s.stalled.into()),
        ("spark_adv", e.out.spark_adv.into()),
        ("isc_duty", (e.out.isc_duty * 100.0).into()),
        // Where each cylinder's latest injection ended, degrees before its intake BDC.
        ("inj_close_deg", e.out.inj_close_deg.clone().into()),
        // Boost plan D13: manifold pressure and the charging parts (null where the engine has
        // none).
        ("map_kpa", (s.map_ratio * e.cfg.baro_kpa).into()),
        ("boost_kpa", ((s.map_ratio - 1.0) * e.cfg.baro_kpa).into()),
        ("boost_duty", e.out.boost_duty.map(|d| d * 100.0).into()),
        ("blower_rpm", roots.map(|b| b.blower_rpm).into()),
        ("bypass", roots.map(|b| b.bypass * 100.0).into()),
        ("turbo_rpm", turbo.map(|b| b.turbo_rpm).into()),
        ("wastegate", turbo.map(|b| b.wastegate * 100.0).into()),
        ("wastegate_shut", e.ctl.faults.wastegate_shut.into()),
        ("map_open", e.ctl.faults.map_open.into()),
        ("cam_open", e.ctl.faults.cam_open.into()),
        ("charge_c", e.out.boost.map(|b| b.charge_c).into()),
        ("ignition", ignition_status(e, commanded)),
        ("hold_speed", e.ctl.hold_speed.into()),
        ("gearbox", gearbox_status(e)),
        ("gearbox_unplugged", e.ctl.faults.gearbox_unplugged.into()),
        ("gearbox_connector", gearbox_connector_status(e)),
        ("egr", egr_status(e)),
    ])
}

/// The exhaust recirculated through the engine's `[egr]` (null where it has none): the
/// regulator's duty as the valve's vacuum follows it, the valve's area, the flow, the manifold's
/// burned-gas share, and the exhaust's and the tube's pressures above ambient.
fn egr_status(e: &EngineSim) -> Value {
    let (Some(def), Some(flow), crate::engine::InductionState::Charged(c)) = (e.cfg.egr.as_ref(), e.state.egr_flow(), &e.state.induction) else { return Value::Null };
    let p_amb = e.cfg.baro_kpa * 1e3;
    map([
        ("duty", (c.egr.duty * 100.0).into()),
        ("valve_mm2", (def.valve_area_at(c.egr.duty) * 1e6).into()),
        ("flow_gps", (flow.flow * 1e3).into()),
        ("share", (c.egr.share * 100.0).into()),
        ("exhaust_kpa", ((flow.p_exhaust - p_amb) / 1e3).into()),
        ("tube_kpa", ((flow.p_tube - p_amb) / 1e3).into()),
    ])
}
