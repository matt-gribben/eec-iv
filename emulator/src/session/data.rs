//! The hex workspace's data commands (analysis-workbench.md Part 5, HX2): read heat, data
//! information, find and the image's checksum.

use super::*;
use crate::datainfo::{self, Pattern};
use crate::program::Loc;
use crate::regions::{RegionKind, RegionMap};

/// Windows `data_info` gives at once.
const MAX_WINDOWS: usize = 4096;
/// Matches and heat runs a command gives by default, and at most.
const DEFAULT_LIMIT: usize = 500;
const MAX_LIMIT: usize = 20_000;

impl Session {
    /// The location ranges a data command covers: `lo..=hi` (one segment), or with neither, the
    /// image (`image_only`: the ROM of an 8061 image, each image bank of an 8065) or every segment.
    fn spans(&self, m: &RegionMap, lo: Option<Addr>, hi: Option<Addr>, image_only: bool) -> Result<Vec<(Loc, Loc)>, String> {
        match (lo, hi) {
            (Some(lo), Some(hi)) => {
                let (Some(l), Some(h)) = (m.loc(lo), m.loc(hi)) else { return Err(format!("{lo} or {hi} is outside the image")) };
                check(l <= h, || "lo must not be above hi".into())?;
                check(m.segment(l) == m.segment(h), || format!("{lo} and {hi} are in different banks"))?;
                Ok(vec![(l, h)])
            }
            (None, None) if image_only && !m.banked() => Ok(vec![(self.img().first as Loc, self.img().last as Loc)]),
            (None, None) => Ok(m.segments().iter().filter(|s| !image_only || s.bank.is_some()).map(|s| (s.lo_loc(), s.hi_loc())).collect()),
            _ => Err("give both lo and hi, or neither".into()),
        }
    }

    /// `read_heat`: the runs of bytes the strategy read as data since `track_reads` went on.
    pub(super) fn read_heat_cmd(&self, lo: Option<Addr>, hi: Option<Addr>, undefined: bool, limit: Option<usize>) -> Response {
        let heat = self.read_heat.as_deref().ok_or("read heat is off: track_reads on:true, then run")?;
        let m = self.region_map()?;
        let limit = limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT);
        let (mut runs, mut more) = (Vec::new(), false);
        let (mut total, mut bytes, mut in_entries, mut undefined_bytes, mut undefined_runs) = (0u64, 0u64, 0u64, 0u64, 0usize);
        for (l, h) in self.spans(&m, lo, hi, false)? {
            for r in datainfo::heat_ranges(&m, heat, l, h) {
                let n = (r.hi - r.lo + 1) as u64;
                total += r.reads;
                bytes += n;
                let open = is_undefined(&r);
                undefined_runs += usize::from(open);
                undefined_bytes += if open { n } else { 0 };
                in_entries += if r.entry.is_some() { n } else { 0 };
                if undefined && !open {
                    continue;
                }
                if runs.len() == limit {
                    more = true;
                    continue;
                }
                runs.push(map([
                    ("lo", m.addr(r.lo).to_string().into()),
                    ("hi", m.addr(r.hi).to_string().into()),
                    ("len", (r.hi - r.lo + 1).into()),
                    ("reads", r.reads.into()),
                    ("kind", r.kind.name().into()),
                    ("entry", r.entry.into()),
                ]));
            }
        }
        Ok(map([
            ("reads", total.into()),
            ("bytes_read", bytes.into()),
            ("in_entries", in_entries.into()),
            ("undefined_bytes", undefined_bytes.into()),
            ("undefined_runs", undefined_runs.into()),
            ("count", runs.len().into()),
            ("more", more.into()),
            ("runs", Value::List(runs)),
        ]))
    }

    /// `data_info`: entropy, byte classes and read heat of `lo..=hi`, per window, with its
    /// histogram.
    pub(super) fn data_info(&self, lo: Addr, hi: Addr, window: Option<u32>) -> Response {
        let m = self.region_map()?;
        let (l, h) = self.spans(&m, Some(lo), Some(hi), false)?[0];
        let len = h - l + 1;
        let size = window.unwrap_or_else(|| (len / 64).next_power_of_two().max(16));
        check(size >= 1, || "window must be 1 or more".into())?;
        check(len.div_ceil(size) as usize <= MAX_WINDOWS, || format!("{} windows of {size} bytes; at most {MAX_WINDOWS}", len.div_ceil(size)))?;
        let bus = &self.st().cpu.bus;
        let none: [u32; 0] = [];
        let heat = self.read_heat.as_deref().unwrap_or(&none);
        let windows: Vec<Value> = datainfo::windows(bus, &m, heat, l, h, size)
            .into_iter()
            .map(|w| {
                let classes: Vec<(&str, Value)> = RegionKind::ALL.iter().zip(w.classes).filter(|(_, n)| *n > 0).map(|(k, n)| (k.name(), n.into())).collect();
                map([
                    ("lo", m.addr(w.lo).to_string().into()),
                    ("hi", m.addr(w.hi).to_string().into()),
                    ("entropy", round3(w.entropy).into()),
                    ("class", w.main_class().name().into()),
                    ("classes", map_vec(classes)),
                    ("reads", w.reads.into()),
                    ("read_bytes", w.read_bytes.into()),
                ])
            })
            .collect();
        let hist = datainfo::histogram(bus, m.banked(), l, h);
        let all = datainfo::bytes(bus, m.banked(), l, h);
        Ok(map([
            ("lo", m.addr(l).to_string().into()),
            ("hi", m.addr(h).to_string().into()),
            ("len", len.into()),
            ("entropy", round3(datainfo::entropy(&all)).into()),
            ("window", size.into()),
            ("heat", self.read_heat.is_some().into()),
            ("histogram", Value::List(hist.iter().map(|&c| c.into()).collect())),
            ("windows", Value::List(windows)),
        ]))
    }

    /// Every match of `what` in `lo..=hi` (one bank), or with neither in the whole image, up to
    /// `limit` (default 500, at most 20000): the matches, whether there were more, and for a
    /// number its raw value.
    pub fn find_matches(&self, what: &FindWhat, lo: Option<Addr>, hi: Option<Addr>, limit: Option<usize>) -> Result<(Vec<datainfo::Found>, bool, Option<i64>), String> {
        let pat = match what {
            FindWhat::Bytes(s) => Pattern::Bytes(datainfo::parse_bytes(s)?),
            FindWhat::Value { value, scale, width, signed } => {
                check(*width == 1 || *width == 2, || "width must be 1 or 2".into())?;
                Pattern::Value { raw: datainfo::raw_of(*value, *scale, *width, *signed)?, width: *width, signed: *signed }
            }
            FindWhat::Text(t) => {
                check(!t.is_empty() && t.len() <= datainfo::MAX_PATTERN && t.is_ascii(), || format!("text: 1 to {} ASCII characters", datainfo::MAX_PATTERN))?;
                Pattern::Text(t.clone())
            }
            FindWhat::Code(c) => {
                check(!c.trim().is_empty() && c.len() <= datainfo::MAX_PATTERN, || format!("code: 1 to {} characters", datainfo::MAX_PATTERN))?;
                Pattern::Code(c.clone())
            }
        };
        let m = self.region_map()?;
        let prog = self.program()?;
        let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        let bus = &self.st().cpu.bus;
        let (mut found, mut more) = (Vec::new(), false);
        for (l, h) in self.spans(&m, lo, hi, true)? {
            // With the limit reached, a find of 0 more says whether there are any.
            let (f, cut) = datainfo::find(bus, prog, &pat, l, h, limit - found.len());
            found.extend(f);
            if cut {
                more = true;
                break;
            }
        }
        let raw = match pat {
            Pattern::Value { raw, .. } => Some(raw),
            _ => None,
        };
        Ok((found, more, raw))
    }

    /// `find`: [`Session::find_matches`].
    pub(super) fn find(&self, what: &FindWhat, lo: Option<Addr>, hi: Option<Addr>, limit: Option<usize>) -> Response {
        let (found, more, raw) = self.find_matches(what, lo, hi, limit)?;
        let m = self.region_map()?;
        let raw: Value = raw.into();
        let list: Vec<Value> = found
            .iter()
            .map(|f| {
                let r = m.at(f.at);
                map([
                    ("addr", m.addr(f.at).to_string().into()),
                    ("len", f.len.into()),
                    ("text", f.text.clone().into()),
                    ("kind", r.map(|r| r.kind.name()).into()),
                    ("entry", r.and_then(|r| r.entry.clone()).into()),
                ])
            })
            .collect();
        Ok(map([("raw", raw), ("count", list.len().into()), ("more", more.into()), ("found", Value::List(list))]))
    }

    /// The image's own checksum over its ROM as it is now (edits included), by the rule its code
    /// uses: an 8061's checksum table (found at load), an 8065's sum loops (`image::code_checksum`).
    /// `None` when the image has neither.
    pub fn image_checksum(&self) -> Result<Option<ImageChecksum>, String> {
        let img = self.img();
        if self.banked() {
            let current = self.current_image().ok_or(SessionError::NoImage)?;
            let (_, banks) = crate::image::classify_with_layout(&current, img.layout.as_ref())?;
            let Some((sum, ranges)) = (!banks.is_empty()).then(|| crate::image::code_checksum(&banks)).flatten() else { return Ok(None) };
            let default_bank = if banks.len() > 1 { 1 } else { banks[0].0 };
            let ranges = ranges.iter().map(|&(b, end)| (Addr::banked(b.unwrap_or(default_bank), 0x2000), Addr::banked(b.unwrap_or(default_bank), end.wrapping_add(1)))).collect();
            Ok(Some(ImageChecksum { rule: ChecksumRule::Code, ranges, sum, table: None, sum_at_load: img.info.checksum }))
        } else {
            let (Some(table), Some(end)) = (img.identity.fingerprint.checksum_table, img.identity.checksum_end) else { return Ok(None) };
            let sum = datainfo::word_sum(&self.st().cpu.bus, false, 0x2000, end as Loc);
            Ok(Some(ImageChecksum { rule: ChecksumRule::Table, ranges: vec![(Addr::plain(0x2000), Addr::plain(end))], sum, table: Some(table), sum_at_load: Some(0) }))
        }
    }

    /// `checksum`: [`Session::image_checksum`], and the sums of `lo..=hi` when given.
    pub(super) fn checksum(&self, lo: Option<Addr>, hi: Option<Addr>) -> Response {
        let img = self.img();
        let bus = &self.st().cpu.bus;
        let current = self.current_image().ok_or(SessionError::NoImage)?;
        let mut v: Vec<(&str, Value)> = vec![
            ("edits", self.st().edits.len().into()),
            ("verdict", img.identity.verdict.to_string().into()),
            ("sha256", crate::sha256::hex(&img.bytes).into()),
            ("sha256_now", crate::sha256::hex(&current).into()),
        ];
        match self.image_checksum()? {
            Some(c) => {
                let ranges = c.ranges.iter().map(|(l, h)| map([("lo", l.to_string().into()), ("hi", h.to_string().into())])).collect();
                v.extend([
                    ("rule", c.rule.name().into()),
                    ("ranges", Value::List(ranges)),
                    ("sum", hex(c.sum)),
                    ("holds", c.holds().into()),
                    ("fix", hex(c.fix())),
                    ("sum_at_load", c.sum_at_load.map(hex).into()),
                ]);
                if let Some(t) = c.table {
                    v.push(("table", hex(t)));
                }
            }
            None => v.push(("rule", Value::Null)),
        }
        if lo.is_some() || hi.is_some() {
            let m = self.region_map()?;
            let (l, h) = self.spans(&m, lo, hi, false)?[0];
            let banked = m.banked();
            v.push((
                "selection",
                map([
                    ("lo", m.addr(l).to_string().into()),
                    ("hi", m.addr(h).to_string().into()),
                    ("word_sum", hex(datainfo::word_sum(bus, banked, l, h))),
                    ("byte_sum", hex(datainfo::byte_sum(bus, banked, l, h) as u16)),
                ]),
            ));
        }
        Ok(map_vec(v))
    }
}

/// Which rule an image's checksum follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChecksumRule {
    /// An 8061's table: a `2000, end` word pair whose range sums to zero.
    Table,
    /// An 8065's sum loops in its code, each over one bank's range.
    Code,
}

impl ChecksumRule {
    pub fn name(self) -> &'static str {
        match self {
            ChecksumRule::Table => "table",
            ChecksumRule::Code => "code",
        }
    }
}

/// An image's own checksum, now.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageChecksum {
    pub rule: ChecksumRule,
    /// The summed ranges (first and last byte).
    pub ranges: Vec<(Addr, Addr)>,
    /// The 16-bit word sum over them now: 0 when it holds.
    pub sum: u16,
    /// An 8061's table address.
    pub table: Option<u16>,
    /// The sum of the file's bytes at load (an 8061's table is found where it is 0).
    pub sum_at_load: Option<u16>,
}

impl ImageChecksum {
    pub fn holds(&self) -> bool {
        self.sum == 0
    }

    /// What to add to any one summed word to make the sum zero.
    pub fn fix(&self) -> u16 {
        0u16.wrapping_sub(self.sum)
    }
}

/// A heat run no ledger entry defines: ROM data (or a recorded lookup) the strategy read.
fn is_undefined(r: &datainfo::HeatRange) -> bool {
    r.entry.is_none() && (r.kind.is_calibration() || matches!(r.kind, RegionKind::Data | RegionKind::Fill))
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}
