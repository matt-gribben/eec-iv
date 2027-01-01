//! The commands that read and change the machine's memory, keep snapshots of it, and read
//! the calibration tables the strategy looks up.

use super::*;

impl Session {
    // -------------------------------------------------------------------------- memory

    pub(super) fn read(&self, at: Addr, len: u16) -> Result<Value, SessionError> {
        let n = len as usize;
        if n == 0 || n > MAX_BYTES {
            return Err(SessionError::Length { bytes: false, max: MAX_BYTES });
        }
        if at.addr as usize + n - 1 > 0xFFFF {
            return Err(SessionError::PastEnd);
        }
        let bus = &self.st().cpu.bus;
        if let Some(b) = at.bank.filter(|&b| !bus.has_image_bank(b)) {
            return Err(SessionError::NoBank(b));
        }
        // A banked read sees what the strategy's data read from that bank sees.
        let bytes: Vec<u8> = (0..n).map(|i| bus.peek_at(at.offset(i as u16))).collect();
        Ok(map([("addr", at.to_string().into()), ("bytes", bytes.into())]))
    }

    pub(super) fn write_ram(&mut self, addr: u16, bytes: Vec<u8>) -> Response {
        let n = bytes.len();
        check(n > 0 && n <= MAX_BYTES, || format!("bytes must hold 1-{MAX_BYTES} values"))?;
        let rom_start = self.st().cpu.bus.rom_start;
        check(addr >= 0x0010 && (addr as usize + n) <= rom_start as usize, || {
            format!("write_ram writes RAM only: 0x0010 to 0x{:04X} (0x0000-0x000F are the zero register and SFRs; ROM edits use poke_cal)", rom_start - 1)
        })?;
        let mem = &mut self.st_mut().cpu.bus.mem;
        mem[addr as usize..addr as usize + n].copy_from_slice(&bytes);
        Ok(map([("addr", hex(addr)), ("written", n.into())]))
    }

    pub(super) fn poke_cal(&mut self, at: Addr, bytes: Vec<u8>) -> Result<Value, SessionError> {
        let n = bytes.len();
        if n == 0 || n > MAX_BYTES {
            return Err(SessionError::Length { bytes: true, max: MAX_BYTES });
        }
        let img = self.img();
        if !img.contains(at, n) {
            return Err(SessionError::NotInImage { what: "poke_cal edits the loaded image only", at, ranges: img.ranges() });
        }
        let st = self.st_mut();
        let group = next_group(&st.edits);
        let old = record_edit(st, at, bytes.clone(), group);
        Ok(map([("addr", at.to_string().into()), ("old", old.into()), ("new", bytes.into()), ("edits", st.edits.len().into())]))
    }

    /// The image's banks in a new file order; the machine and the edits are unchanged.
    pub(super) fn remap(&mut self, order: Vec<u8>) -> Result<Value, SessionError> {
        let current = self.current_image().ok_or(SessionError::NoImage)?;
        let img = self.img();
        let (bytes, layout) = crate::image::remap(&img.info, &current, &order)?;
        // The original bytes in the new order, so an export still writes the edits over them.
        let (orig, _) = crate::image::remap(&img.info, &img.bytes, &order)?;
        let (info, _) = crate::image::classify_with_layout(&bytes, Some(&layout))?;
        let img = &mut self.loaded.as_mut().ok_or(SessionError::NoImage)?.image;
        img.bytes = orig;
        img.info = info;
        img.layout = Some(layout);
        Ok(map([("bank_map", Value::List(order.iter().map(|&b| Value::from(b)).collect())), ("size", bytes.len().into())]))
    }

    /// Sets the word at `at` so the image's own checksum ([`Session::image_checksum`]: an 8061's
    /// table, an 8065's sum loops) sums to zero, as an edit. `at` must be an even word inside a
    /// summed range.
    pub(super) fn fix_checksum(&mut self, at: Addr) -> Result<Value, SessionError> {
        let img = self.img();
        if !img.contains(at, 2) {
            return Err(SessionError::NotInImage { what: "fix_checksum", at, ranges: img.ranges() });
        }
        let c = self.image_checksum()?.ok_or(SessionError::NoChecksumLoop)?;
        let banked = self.banked();
        let bank = |a: Addr| if banked { a.bank.unwrap_or(crate::image::BOOT_BANK) } else { 0 };
        let summed = c.ranges.iter().any(|&(lo, hi)| bank(lo) == bank(at) && at.addr >= lo.addr && (at.addr - lo.addr).is_multiple_of(2) && at.addr < hi.addr);
        if !summed {
            return Err(SessionError::NotSummed(at));
        }
        let bus = &self.st().cpu.bus;
        let old = u16::from_le_bytes([bus.rom_at(at), bus.rom_at(at.offset(1))]);
        let new = old.wrapping_sub(c.sum);
        let r = self.poke_cal(at, new.to_le_bytes().to_vec())?;
        Ok(map([("at", at.to_string().into()), ("rule", c.rule.name().into()), ("sum_before", hex(c.sum)), ("old", hex(old)), ("new", hex(new)), ("edits", r.get("edits").cloned().unwrap_or(Value::Null))]))
    }

    /// The edits as made (`edits`, oldest first, each with its group) and the net change against
    /// the image as loaded (`net`, [`Session::net_edits`]).
    pub(super) fn edits(&self) -> Value {
        let list: Vec<Value> = self
            .st()
            .edits
            .iter()
            .map(|e| map([("addr", e.addr.to_string().into()), ("old", e.old.clone().into()), ("new", e.new.clone().into()), ("group", e.group.into())]))
            .collect();
        let groups = edit_groups(&self.st().edits);
        map([("count", list.len().into()), ("groups", groups.into()), ("edits", Value::List(list)), ("net", self.net_edits())])
    }

    /// Undoes the last `last` groups of edits (one action each: a `poke_cal`, or a `set_cal` of
    /// many targets), or all of them.
    pub(super) fn undo_edits(&mut self, last: Option<usize>) -> Response {
        let st = self.st_mut();
        let groups = edit_groups(&st.edits);
        let n = last.unwrap_or(groups);
        check(n <= groups, || format!("there are only {groups} edits to undo"))?;
        for _ in 0..n {
            let g = st.edits.last().expect("counted").group;
            while st.edits.last().is_some_and(|e| e.group == g) {
                let e = st.edits.pop().expect("checked");
                write_rom(&mut st.cpu, e.addr, &e.old);
            }
        }
        Ok(map([("undone", n.into()), ("remaining", edit_groups(&st.edits).into())]))
    }

    // -------------------------------------------------------------------------- snapshots

    pub(super) fn snapshot(&mut self, name: String) -> Response {
        check(!name.is_empty() && name.len() <= 64, || "a snapshot name is 1-64 characters".into())?;
        check(name != CURRENT, || format!("'{CURRENT}' is reserved: diff uses it for the machine as it is now"))?;
        let state = self.st().clone();
        match self.snapshots.iter_mut().find(|(n, _)| *n == name) {
            Some((_, s)) => *s = state,
            None => {
                check(self.snapshots.len() < MAX_SNAPSHOTS, || {
                    format!("at most {MAX_SNAPSHOTS} snapshots; drop one with drop_snapshot, or reuse a name to replace that snapshot")
                })?;
                self.snapshots.push((name.clone(), state));
            }
        }
        Ok(map([("name", name.into()), ("time_s", self.now_s().into()), ("snapshots", self.snapshots.len().into())]))
    }

    pub(super) fn drop_snapshot(&mut self, name: &str) -> Response {
        self.find_snapshot(name)?;
        self.snapshots.retain(|(n, _)| n != name);
        Ok(map([("name", name.into()), ("snapshots", self.snapshots.len().into())]))
    }

    pub(super) fn find_snapshot(&self, name: &str) -> Result<&State, String> {
        self.snapshots.iter().find(|(n, _)| n == name).map(|(_, s)| s).ok_or_else(|| {
            let known: Vec<&str> = self.snapshots.iter().map(|(n, _)| n.as_str()).collect();
            format!("no snapshot named '{name}' (have: {})", if known.is_empty() { "none".into() } else { known.join(", ") })
        })
    }

    pub(super) fn restore(&mut self, name: &str) -> Response {
        let s = self.find_snapshot(name)?.clone();
        self.loaded_mut().state = s;
        // A scan job belongs to the run it started in: the restored machine never ran it (its DCL
        // exchange, if any, is the snapshot's own).
        self.scan.drop_job();
        // Nor does the restored machine run one (its link's exchange, its bus reader).
        let st = self.st_mut();
        if let Some(l) = st.link.as_mut() {
            l.stop_task();
        }
        st.scp_reader = None;
        // The snapshot's PATS route was laid for the key then; lay it for the key now.
        self.lay_pats_route();
        Ok(map([("name", name.into()), ("time_s", self.now_s().into()), ("edits", self.st().edits.len().into())]))
    }

    pub(super) fn snapshot_list(&self) -> Value {
        let list = self
            .snapshots
            .iter()
            .map(|(n, s)| {
                map([
                    ("name", n.clone().into()),
                    ("time_s", (s.cpu.bus.periph.states as f64 / s.cpu.states_per_second() as f64).into()),
                    ("plant", s.plant.kind().name().into()),
                    ("edits", s.edits.len().into()),
                ])
            })
            .collect();
        map([("snapshots", Value::List(list))])
    }

    pub(super) fn diff(&self, a: &str, b: Option<&str>) -> Response {
        let sa = self.find_snapshot(a)?;
        let b = b.filter(|&b| b != CURRENT);
        let sb = match b {
            Some(b) => self.find_snapshot(b)?,
            None => self.st(),
        };
        let (ba, bb) = (&sa.cpu.bus, &sb.cpu.bus);
        let changes: Vec<Value> = (0..0x2000u16)
            .filter_map(|addr| {
                let (x, y) = (ba.peek8(addr), bb.peek8(addr));
                (x != y).then(|| map([("addr", hex(addr)), ("a", x.into()), ("b", y.into())]))
            })
            .collect();
        let rom_differ = (0x2000usize..=0xFFFF).filter(|&i| ba.mem[i] != bb.mem[i]).count();
        let t = |s: &State| s.cpu.bus.periph.states as f64 / s.cpu.states_per_second() as f64;
        Ok(map([
            ("a", a.into()),
            ("b", b.unwrap_or("current").into()),
            ("time_a", t(sa).into()),
            ("time_b", t(sb).into()),
            ("count", changes.len().into()),
            ("changes", Value::List(changes)),
            ("rom_bytes_differ", rom_differ.into()),
        ]))
    }

    // -------------------------------------------------------------------------- tables

    // Gate: CONSUMERS[definition] "session lookups" (names from the verified definition only).
    pub(super) fn lookups(&self) -> Value {
        let (img, st) = (self.img(), self.st());
        let def = img.definition.as_ref();
        let sps = st.cpu.states_per_second() as f64;
        let secs = |state: u64| Value::from(state as f64 / sps);
        let tables: Vec<Value> = st
            .cursor
            .tables()
            .into_iter()
            .map(|(addr, h)| {
                let t = def.and_then(|d| d.table_at(addr));
                map([
                    ("addr", hex(addr)),
                    ("name", t.map(|t| t.name.clone()).into()),
                    ("definition", t.and(def).map(|d| d.name.clone()).into()),
                    ("confirmed", t.and_then(|t| tables::confirmed(t, &st.cursor)).into()),
                    ("cols", h.ncols.into()),
                    ("rows_seen", (h.max_row as u16 + 1).into()),
                    ("row", h.row.into()),
                    ("col", h.col.into()),
                    ("count", h.count.into()),
                    ("last_s", secs(h.state)),
                ])
            })
            .collect();
        let functions: Vec<Value> = st
            .cursor
            .functions()
            .into_iter()
            .map(|(addr, h)| {
                let f = def.and_then(|d| d.function_at(addr));
                map([
                    ("addr", hex(addr)),
                    ("name", f.map(|f| f.name.clone()).into()),
                    ("definition", f.and(def).map(|d| d.name.clone()).into()),
                    ("confirmed", f.map(|f| function_confirmed(f, &h)).into()),
                    ("word", h.word.into()),
                    ("input", h.input.into()),
                    ("x_signed", h.x_signed.into()),
                    ("y_signed", h.y_signed.into()),
                    ("count", h.count.into()),
                    ("last_s", secs(h.state)),
                ])
            })
            .collect();
        map([("tables", Value::List(tables)), ("functions", Value::List(functions))])
    }

    /// What [`crate::details`] builds bundles from: this session's machine, lookup record, code
    /// map, identity and verified ledger, whose table and curve entries are left out when the
    /// ledger withholds its definition from the image (F14).
    pub(super) fn details_scope(&self) -> details::Scope<'_> {
        let (img, st) = (self.img(), self.st());
        details::Scope { cpu: &st.cpu, cursor: &st.cursor, code: &img.code, identity: &img.identity, ledger: img.ledger.as_deref(), definition_withheld: img.definition_withheld, image: &img.name, prog: self.program().ok(), bank: None }
    }

    /// The details of the table or curve at `addr` (the `lookup_details` command's).
    pub fn lookup_details(&self, addr: u16, kind: Option<LookupKind>) -> Result<details::Details, String> {
        details::details(&self.details_scope(), addr, kind)
    }

    // Gate: CONSUMERS[definition] "session undefined" (undefined against the verified definition).
    pub(super) fn undefined(&self, with_details: bool) -> Value {
        let (img, st) = (self.img(), self.st());
        let scope = self.details_scope();
        let list: Vec<Value> = details::undefined(&st.cursor, img.definition.as_ref())
            .into_iter()
            .map(|(kind, addr)| {
                let mut v = vec![("kind".to_string(), Value::from(kind.name())), ("addr".to_string(), hex(addr))];
                match kind {
                    LookupKind::Table => {
                        let h = st.cursor.get(addr).expect("listed from the record");
                        v.extend([("cols".to_string(), h.ncols.into()), ("rows_seen".to_string(), (h.max_row as u16 + 1).into()), ("count".to_string(), h.count.into())]);
                    }
                    LookupKind::Function => {
                        let h = st.cursor.get_fn(addr).expect("listed from the record");
                        v.extend([("word".to_string(), h.word.into()), ("x_signed".to_string(), h.x_signed.into()), ("y_signed".to_string(), h.y_signed.into()), ("count".to_string(), h.count.into())]);
                    }
                }
                let calls: Vec<Value> = st.cursor.callers(addr).into_iter().map(hex).collect();
                v.push(("returns".to_string(), Value::List(calls)));
                if with_details {
                    v.push(("details".to_string(), details::details(&scope, addr, Some(kind)).map_or_else(Value::Str, |d| d.value())));
                }
                Value::Map(v)
            })
            .collect();
        map([("strategy", img.identity.key().to_string().into()), ("definition", img.definition.as_ref().map(|d| d.name.clone()).into()), ("count", list.len().into()), ("lookups", Value::List(list))])
    }

    // Gate: CONSUMERS[definition] "session definition" (the verified ledger's definition only).
    pub(super) fn definition(&self) -> Value {
        let (img, st) = (self.img(), self.st());
        let Some(d) = img.definition.as_ref() else {
            return map([("name", Value::Null), ("source", Value::Null), ("match", match_value(&img.matched)), ("tables", Value::List(vec![])), ("functions", Value::List(vec![]))]);
        };
        let axis = |a: &tables::Axis| map([("name", a.name.clone().into()), ("unit", a.unit.clone().into()), ("labels", a.labels.clone().into())]);
        let tables: Vec<Value> = d
            .tables
            .iter()
            .map(|t| {
                map([
                    ("name", t.name.clone().into()),
                    ("addr", hex(t.addr)),
                    ("group", t.group.name().into()),
                    ("rows", t.nrows().into()),
                    ("cols", t.ncols().into()),
                    ("signed", t.signed.into()),
                    ("scale", t.scale.into()),
                    ("unit", t.unit.clone().into()),
                    ("decimals", t.decimals.into()),
                    ("row_axis", axis(&t.rows)),
                    ("col_axis", axis(&t.cols)),
                    ("used_when", t.used_when.clone().into()),
                    ("notes", t.notes.clone().into()),
                    ("confirmed", tables::confirmed(t, &st.cursor).into()),
                ])
            })
            .collect();
        let functions: Vec<Value> = d
            .functions
            .iter()
            .map(|f| {
                map([
                    ("name", f.name.clone().into()),
                    ("addr", hex(f.addr)),
                    ("group", f.group.name().into()),
                    ("width", if f.width == Width::Word { "word" } else { "byte" }.into()),
                    ("x_signed", f.x_signed.into()),
                    ("y_signed", f.y_signed.into()),
                    ("x_name", f.x_name.clone().into()),
                    ("x_unit", f.x_unit.clone().into()),
                    ("x_scale", f.x_scale.into()),
                    ("y_unit", f.y_unit.clone().into()),
                    ("y_scale", f.y_scale.into()),
                    ("y_decimals", f.y_decimals.into()),
                    ("confirmed", st.cursor.get_fn(f.addr).map(|h| function_confirmed(f, &h)).into()),
                ])
            })
            .collect();
        map([("name", d.name.clone().into()), ("source", d.source.clone().into()), ("match", match_value(&img.matched)), ("tables", Value::List(tables)), ("functions", Value::List(functions))])
    }

    pub(super) fn table_cells(&self, addr: u16, rows: u16, cols: u16, signed: bool) -> Response {
        check((1..=MAX_TABLE_DIM).contains(&rows) && (1..=MAX_TABLE_DIM).contains(&cols), || format!("rows and cols must be 1-{MAX_TABLE_DIM}"))?;
        let n = rows as usize * cols as usize;
        check(addr as usize + n - 1 <= 0xFFFF, || "the table runs past 0xFFFF".into())?;
        // In the bank the strategy read it in (EEC-V V3d), where it has been looked up.
        let bank = self.st().cursor.get(addr).and_then(|h| h.bank);
        let cells = tables::read_cells(&self.st().cpu.bus, Addr { bank, addr }, n, signed);
        let grid: Vec<Value> = cells.chunks(cols as usize).map(|r| Value::List(r.iter().map(|&c| Value::Int(c as i64)).collect())).collect();
        Ok(map([("addr", hex(addr)), ("rows", rows.into()), ("cols", cols.into()), ("signed", signed.into()), ("cells", Value::List(grid))]))
    }

    pub(super) fn function_points(&self, addr: u16, word: bool, x_signed: bool, y_signed: bool) -> Value {
        let width = if word { Width::Word } else { Width::Byte };
        let bank = self.st().cursor.get_fn(addr).and_then(|h| h.bank);
        let pts = tables::read_function(&self.st().cpu.bus, Addr { bank, addr }, width, x_signed, y_signed);
        let list: Vec<Value> = pts.iter().map(|&(x, y)| Value::List(vec![Value::Int(x as i64), Value::Int(y as i64)])).collect();
        map([("addr", hex(addr)), ("word", word.into()), ("x_signed", x_signed.into()), ("y_signed", y_signed.into()), ("points", Value::List(list))])
    }

    /// The program database of the loaded image (`crate::program`), built on first use from the
    /// image as loaded (its bank layout included): calibration edits do not change it.
    pub fn program(&self) -> Result<&Program, String> {
        let img = self.img();
        img.program
            .get_or_init(|| {
                let mut cpu = crate::machine_with_layout(&img.bytes, img.layout.as_ref())?;
                // Rebuild from the original bytes, but preserve the profile's
                // register-addressing rule. Do not copy live RAM or the current RB.
                if let (Some(dst), Some(src)) = (cpu.bus.x65.as_deref_mut(), self.st().cpu.bus.x65.as_deref()) {
                    dst.word_direct_a0 = src.word_direct_a0;
                }
                Ok(Arc::new(Program::build(&cpu.bus, &img.code)))
            })
            .as_ref()
            .map(|p| p.as_ref())
            .map_err(Clone::clone)
    }

    /// Select the listing bank independently of the live fetch and data banks.
    fn listing_bank(&self, addr: Addr) -> Result<u8, SessionError> {
        let bank = addr.bank.unwrap_or(crate::image::BOOT_BANK);
        if bank > crate::addr::MAX_BANK || !self.st().cpu.bus.has_image_bank(bank) {
            return Err(SessionError::NoBank(bank));
        }
        Ok(bank)
    }

    pub(super) fn instruction_operands(&self, addr: Addr) -> Response {
        let bank = self.listing_bank(addr)?;
        let cpu = &self.st().cpu;
        let p = self.program()?;
        check(addr.addr >= p.rom_start, || format!("{addr} is below ROM"))?;
        let at = p.loc(addr)?;
        let ins = if p.banked { cpu.decode_in_bank(bank, addr.addr) } else { cpu.decode_at(addr.addr) };
        check(addr.addr as u32 + ins.len as u32 <= 0x10000, || format!("instruction at {addr} crosses the bank boundary"))?;
        check(!matches!(ins.kind, crate::decode::Kind::Illegal(_)), || format!("illegal opcode at {addr}"))?;
        Ok(p.operands_value(&ins, at, self.executed()))
    }

    pub(super) fn disassemble(&self, addr: Addr, count: u16) -> Response {
        check((1..=MAX_DISASSEMBLE).contains(&count), || format!("count must be 1-{MAX_DISASSEMBLE}"))?;
        let bank = self.listing_bank(addr)?;
        let cpu = &self.st().cpu;
        let banked = self.banked();
        let mut out = Vec::new();
        let mut a = addr.addr as u32;
        for _ in 0..count {
            if a > 0xFFFF {
                break;
            }
            let pc = a as u16;
            let at = if banked && pc >= 0x2000 { Addr::banked(bank, pc) } else { Addr::plain(pc) };
            let ins = if banked { cpu.decode_in_bank(bank, pc) } else { cpu.decode_at(pc) };
            let len = (ins.len as u32).max(1);
            let bytes: Vec<String> = (a..(a + len).min(0x10000)).map(|i| {
                let b = if banked { cpu.bus.peek65(bank, i as u16) } else { cpu.bus.peek8(i as u16) };
                format!("{b:02x}")
            }).collect();
            out.push(map([("addr", at.to_string().into()), ("bytes", bytes.join(" ").into()), ("text", ins.to_string().into())]));
            a += len;
        }
        Ok(map([("instructions", Value::List(out))]))
    }
}
