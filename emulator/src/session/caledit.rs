//! The calibration editor's commands (`docs/plans/constants-editor.md` CE0): `set_cal` and
//! `revert_cal` over [`crate::caledit`]'s typed targets, and the net view `edits` gives. Every
//! front end edits through these, so the UI computes no bytes of its own.

use super::*;
use crate::caledit::{self, CalEditError, CalTarget, CalValue, ConstantRow, Field, NetChange, NetValue, Store};
use crate::regions::{self, RegionKind};
use std::collections::BTreeMap;

/// One edit, checked and encoded, waiting to be written.
struct Planned {
    target: CalTarget,
    field: Field,
    new: Vec<u8>,
}

impl Session {
    /// The image's byte at `at` as the editor sees it: the ROM's, but under a host patch the
    /// image's own byte (a PATS route's patch is not the user's edit).
    fn image_byte(&self, at: Addr) -> u8 {
        let st = self.st();
        let key = byte_key(at);
        st.host_patches.iter().find(|p| byte_key(p.at) == key).map_or_else(|| st.cpu.bus.rom_at(at), |p| p.old)
    }

    /// Checks and encodes `edits` against the image, each seeing the ones before it (two flags of
    /// one byte, two X of one curve). Nothing is written.
    fn plan_cal(&self, edits: Vec<(CalTarget, CalValue)>) -> Result<Vec<Planned>, CalEditError> {
        let img = self.loaded.as_ref().ok_or(CalEditError::NoImage)?;
        let image = &img.image;
        let prog = self.program().map_err(CalEditError::NoProgram)?;
        let mut pending: BTreeMap<ByteKey, u8> = BTreeMap::new();
        let mut out = Vec::with_capacity(edits.len());
        for (target, value) in edits {
            let field = {
                let rom = |a: Addr| pending.get(&byte_key(a)).copied().unwrap_or_else(|| self.image_byte(a));
                caledit::resolve(image.ledger.as_deref(), image.definition_withheld, &rom, &target)?
            };
            check_editable(image, prog, &field)?;
            let now: Vec<u8> = (0..field.len).map(|k| field.at.offset(k as u16)).map(|a| pending.get(&byte_key(a)).copied().unwrap_or_else(|| self.image_byte(a))).collect();
            let new = field.encode(&value, &now)?;
            for (k, &b) in new.iter().enumerate() {
                pending.insert(byte_key(field.at.offset(k as u16)), b);
            }
            out.push(Planned { target, field, new });
        }
        Ok(out)
    }

    /// Applies `edits` as one action (one undo step), all or none: a refusal of any writes
    /// nothing. Returns each edit with the bytes it replaced and the value read back from the ROM.
    pub(super) fn set_cal(&mut self, edits: Vec<(CalTarget, CalValue)>) -> Result<Value, CalEditError> {
        if edits.is_empty() || edits.len() > caledit::MAX_BYTES {
            return Err(CalEditError::Length { max: caledit::MAX_BYTES });
        }
        let plan = self.plan_cal(edits)?;
        Ok(self.write_plan(plan))
    }

    /// Writes the image's bytes as loaded back over each target, as one action.
    pub(super) fn revert_cal(&mut self, targets: Vec<CalTarget>) -> Result<Value, CalEditError> {
        if targets.is_empty() || targets.len() > caledit::MAX_BYTES {
            return Err(CalEditError::Length { max: caledit::MAX_BYTES });
        }
        let img = self.loaded.as_ref().ok_or(CalEditError::NoImage)?;
        let base = baseline(&self.st().edits, &img.image.saved);
        let mut plan = Vec::with_capacity(targets.len());
        for target in targets {
            let rom = |a: Addr| self.image_byte(a);
            let field = caledit::resolve(img.image.ledger.as_deref(), img.image.definition_withheld, &rom, &target)?;
            if !img.image.contains(field.at, field.len) {
                return Err(CalEditError::NotInImage { at: field.at, ranges: img.image.ranges() });
            }
            let new = (0..field.len).map(|k| field.at.offset(k as u16)).map(|a| base.get(&byte_key(a)).copied().unwrap_or_else(|| self.image_byte(a))).collect();
            plan.push(Planned { target, field, new });
        }
        Ok(self.write_plan(plan))
    }

    /// Writes planned edits as one group; an edit that changes no byte is reported, not recorded.
    fn write_plan(&mut self, plan: Vec<Planned>) -> Value {
        let st = self.st_mut();
        let group = next_group(&st.edits);
        let mut written = 0usize;
        let mut list = Vec::with_capacity(plan.len());
        for p in plan {
            let old: Vec<u8> = (0..p.new.len()).map(|k| st.cpu.bus.rom_at(p.field.at.offset(k as u16))).collect();
            let changed = old != p.new;
            if changed {
                record_edit(st, p.field.at, p.new.clone(), group);
                written += 1;
            }
            let mut f = caledit::target_fields(&p.target);
            f.push(("addr".into(), p.field.at.to_string().into()));
            f.push(("old".into(), old.clone().into()));
            f.push(("new".into(), p.new.clone().into()));
            if p.field.store != Store::Bytes {
                f.push(("was".into(), p.field.decode(&old).into()));
                f.push(("value".into(), p.field.decode(&p.new).into()));
            }
            f.push(("changed".into(), changed.into()));
            list.push(Value::Map(f));
        }
        let mut out = vec![("written".to_string(), written.into())];
        if written > 0 {
            out.push(("group".into(), group.into()));
        }
        out.push(("edits".into(), Value::List(list)));
        out.push(("groups".into(), edit_groups(&st.edits).into()));
        Value::Map(out)
    }

    /// The net change: every byte that differs from the image as loaded, in runs, each run named
    /// by what owns it (a ledger entry, else the program database's or the address's kind), with
    /// a ledger entry's changed values before and after.
    pub fn net_changes(&self) -> Vec<NetChange> {
        let Some(st) = self.state() else { return Vec::new() };
        let base = baseline(&st.edits, &self.img().saved);
        let differing: Vec<Diff> = base
            .iter()
            .filter_map(|(&k, &old)| {
                let now = self.image_byte(addr_of_key(k));
                (now != old).then_some((k, old, now))
            })
            .collect();
        let map = self.region_map().ok();
        let owner = |k: ByteKey| map.as_ref().and_then(|m| m.loc(addr_of_key(k)).and_then(|l| m.index_of(l)));
        let mut runs: Vec<Vec<Diff>> = Vec::new();
        for d in differing {
            let joins = runs.last().and_then(|r| r.last()).is_some_and(|p| p.0 .0 == d.0 .0 && p.0 .1.checked_add(1) == Some(d.0 .1) && owner(p.0) == owner(d.0));
            if joins {
                runs.last_mut().expect("checked").push(d);
            } else {
                runs.push(vec![d]);
            }
        }
        runs.iter()
            .map(|run| {
                let region = owner(run[0].0).and_then(|i| map.as_ref().map(|m| &m.regions()[i]));
                let entry = region.and_then(|r| r.entry.clone());
                NetChange {
                    at: addr_of_key(run[0].0),
                    old: run.iter().map(|d| d.1).collect(),
                    new: run.iter().map(|d| d.2).collect(),
                    kind: region.map(|r| r.kind.name()),
                    name: entry.as_ref().and(region.and_then(|r| r.name.clone())),
                    values: entry.as_deref().map_or(Vec::new(), |e| self.entry_values(e, run, &base)),
                    entry,
                }
            })
            .collect()
    }

    /// [`Session::net_changes`] as the `edits` command gives it.
    pub(super) fn net_edits(&self) -> Value {
        let list = self
            .net_changes()
            .into_iter()
            .map(|n| {
                let mut f: Vec<(String, Value)> = vec![
                    ("addr".into(), n.at.to_string().into()),
                    ("len".into(), n.old.len().into()),
                    ("old".into(), n.old.into()),
                    ("new".into(), n.new.into()),
                    ("kind".into(), n.kind.map_or(Value::Null, Value::from)),
                ];
                if let Some(e) = n.entry {
                    f.push(("entry".into(), e.into()));
                }
                if let Some(name) = n.name {
                    f.push(("name".into(), name.into()));
                }
                if !n.values.is_empty() {
                    let values = n
                        .values
                        .iter()
                        .map(|v| {
                            let mut f: Vec<(String, Value)> = caledit::target_fields(&v.target).into_iter().filter(|(k, _)| k != "target").collect();
                            f.push(("was".into(), v.was.into()));
                            f.push(("value".into(), v.value.into()));
                            Value::Map(f)
                        })
                        .collect();
                    f.push(("values".into(), Value::List(values)));
                }
                Value::Map(f)
            })
            .collect();
        Value::List(list)
    }

    /// The elements of ledger entry `entry` (`scalar.id`, `flag.id`, `table.id`, `function.id`)
    /// whose bytes lie in `run`, each with its value as loaded and now.
    fn entry_values(&self, entry: &str, run: &[Diff], base: &BTreeMap<ByteKey, u8>) -> Vec<NetValue> {
        let Some(l) = self.loaded.as_ref().and_then(|l| l.image.ledger.as_deref()) else { return Vec::new() };
        let (kind, id) = entry.split_once('.').unwrap_or(("", entry));
        let id = id.to_string();
        let targets: Vec<CalTarget> = match kind {
            "scalar" => l.scalar(&id).map_or(Vec::new(), |s| (0..s.count.max(1)).map(|index| CalTarget::Scalar { id: id.clone(), index }).collect()),
            "flag" => vec![CalTarget::Flag { id }],
            "table" => l.table(&id).map_or(Vec::new(), |t| (0..t.def.nrows()).flat_map(|row| (0..t.def.ncols()).map(move |col| (row, col))).map(|(row, col)| CalTarget::TableCell { id: id.clone(), row, col }).collect()),
            "function" => l.function(&id).map_or(Vec::new(), |c| {
                let n = caledit::curve_xs(Addr { bank: c.def.bank, addr: c.def.addr }, c.def.width, c.def.x_signed, &|a| self.image_byte(a)).len();
                (0..n).flat_map(|point| [caledit::CurveAxis::X, caledit::CurveAxis::Y].map(|axis| CalTarget::CurvePoint { id: id.clone(), point, axis })).collect()
            }),
            _ => Vec::new(),
        };
        let rom = |a: Addr| self.image_byte(a);
        targets
            .into_iter()
            .filter_map(|target| {
                let field = caledit::resolve(Some(l), false, &rom, &target).ok()?;
                let keys = field_keys(&field);
                if !keys.iter().any(|k| run.iter().any(|d| d.0 == *k)) {
                    return None;
                }
                let (was, now) = self.was_and_now(&keys, base);
                Some(NetValue { target, was: field.decode(&was), value: field.decode(&now) })
            })
            .collect()
    }

    /// The bytes at `keys` as loaded and now.
    fn was_and_now(&self, keys: &[ByteKey], base: &BTreeMap<ByteKey, u8>) -> (Vec<u8>, Vec<u8>) {
        let now: Vec<u8> = keys.iter().map(|&k| self.image_byte(addr_of_key(k))).collect();
        let was = keys.iter().zip(&now).map(|(k, &n)| base.get(k).copied().unwrap_or(n)).collect();
        (was, now)
    }

    /// Changes whenever the image's bytes, or the baseline they are measured from, can have
    /// changed for the editor's views: an edit, an undo or a revert (the record's length and its
    /// newest group), a host route laid or lifted, or a save. A front end caches
    /// [`Session::constants`] and [`Session::net_changes`] on it.
    pub fn edit_version(&self) -> EditVersion {
        let saves = self.image().map_or(0, |i| i.saves);
        self.state().map_or((0, 0, 0, 0), |st| (st.edits.len(), st.edits.last().map_or(0, |e| e.group), st.host_patches.len(), saves))
    }

    /// Whether any byte of the image differs from its file (as loaded, or as last saved).
    pub fn unsaved(&self) -> bool {
        let Some(loaded) = self.loaded.as_ref() else { return false };
        baseline(&loaded.state.edits, &loaded.image.saved).iter().any(|(&k, &b)| self.image_byte(addr_of_key(k)) != b)
    }

    /// Every byte an edit has touched (or a save recorded), with the image's value now: what a
    /// save makes the baseline.
    pub(super) fn touched_now(&self) -> Vec<(ByteKey, u8)> {
        let Some(loaded) = self.loaded.as_ref() else { return Vec::new() };
        baseline(&loaded.state.edits, &loaded.image.saved).keys().map(|&k| (k, self.image_byte(addr_of_key(k)))).collect()
    }

    /// The verified ledger's constants: each scalar (each element of one with `count` > 1) and
    /// each flag, in ledger order, with its value now, as loaded where they differ, and in the
    /// reference member, and why it cannot be edited here if so. Empty with no ledger.
    pub fn constants(&self) -> Vec<ConstantRow> {
        let Some(loaded) = self.loaded.as_ref() else { return Vec::new() };
        let image = &loaded.image;
        let Some(l) = image.ledger.as_deref() else { return Vec::new() };
        let st = &loaded.state;
        let base = baseline(&st.edits, &image.saved);
        let prog = self.program();
        let rom = |a: Addr| self.image_byte(a);
        let patched: Vec<ByteKey> = st.host_patches.iter().map(|p| byte_key(p.at)).collect();
        let row = |target: CalTarget, entry: String, name: String, index: Option<usize>, unit: String, label: crate::defs::Label, reference: Option<f64>, fixed: Option<f64>| {
            let field = caledit::resolve(Some(l), false, &rom, &target);
            let (value, was, at, store, host_patched) = match &field {
                Ok(f) => {
                    let keys = field_keys(f);
                    let (was, now) = self.was_and_now(&keys, &base);
                    let (v, w) = (f.decode(&now), f.decode(&was));
                    (Some(v), (was != now).then_some(w), Some(f.at), Some(f.store), keys.iter().any(|k| patched.contains(k)))
                }
                Err(_) => (fixed, None, None, None, false),
            };
            let locked = match (&field, &prog) {
                (Err(e), _) => Some(e.clone()),
                _ if image.definition_withheld => Some(CalEditError::DefinitionWithheld),
                (Ok(_), Err(why)) => Some(CalEditError::NoProgram(why.clone())),
                (Ok(f), Ok(p)) => check_editable(image, p, f).err(),
            };
            ConstantRow { target, entry, name, index, at, store, unit, value, was, reference, label, locked, host_patched }
        };
        let mut rows = Vec::new();
        for s in &l.scalars {
            let count = s.count.max(1);
            for index in 0..count {
                let scale = s.scale.unwrap_or(1.0);
                let reference = s.reference.as_ref().and_then(|r| r.get(index)).map(|&r| r as f64 * scale);
                let name = if count > 1 { format!("{} [{index}]", s.name) } else { s.name.clone() };
                let target = CalTarget::Scalar { id: s.id.clone(), index };
                rows.push(row(target, format!("scalar.{}", s.id), name, (count > 1).then_some(index), s.unit.clone().unwrap_or_default(), s.meta.label, reference, s.value));
            }
        }
        for f in &l.flags {
            let target = CalTarget::Flag { id: f.id.clone() };
            rows.push(row(target, format!("flag.{}", f.id), f.name.clone(), None, String::new(), f.meta.label, f.reference.map(f64::from), None));
        }
        rows
    }
}

/// A byte's address with the 8065 boot bank as no bank ([`byte_key`]).
pub(super) type ByteKey = (Option<u8>, u16);

/// [`Session::edit_version`]: the edit record's length and newest group, the host patches laid,
/// and the saves made.
pub type EditVersion = (usize, u32, usize, u32);

/// A byte that differs: where, as loaded, now.
type Diff = (ByteKey, u8, u8);

fn addr_of_key(k: ByteKey) -> Addr {
    Addr { bank: k.0, addr: k.1 }
}

fn field_keys(f: &Field) -> Vec<ByteKey> {
    (0..f.len).map(|k| byte_key(f.at.offset(k as u16))).collect()
}

/// The image's bytes as loaded, for every byte the edit record touches: each byte's `old` in the
/// first edit that wrote it (the record holds every ROM change since the load).
fn baseline(edits: &[CalEdit], saved: &BTreeMap<ByteKey, u8>) -> BTreeMap<ByteKey, u8> {
    let mut base = saved.clone();
    for e in edits {
        for (k, &b) in e.old.iter().enumerate() {
            base.entry(byte_key(e.addr.offset(k as u16))).or_insert(b);
        }
    }
    base
}

/// A field may be edited when its bytes are in the image and none of them is code: a scalar the
/// ledger places inside an instruction, or a byte the program database claims (D9).
fn check_editable(image: &Image, prog: &Program, field: &Field) -> Result<(), CalEditError> {
    if !image.contains(field.at, field.len) {
        return Err(CalEditError::NotInImage { at: field.at, ranges: image.ranges() });
    }
    if field.in_code {
        return Err(CalEditError::Code { at: field.at, kind: RegionKind::Code.name() });
    }
    for k in 0..field.len {
        let a = field.at.offset(k as u16);
        let loc = prog.loc(a).map_err(|_| CalEditError::NotInImage { at: a, ranges: image.ranges() })?;
        if let Some(kind) = regions::program_kind(prog, loc) {
            return Err(CalEditError::Code { at: a, kind: kind.name() });
        }
    }
    Ok(())
}
