//! Connector faces (EEC-V build plan V4h, D16): the module's connector as you would probe it,
//! from a definitions file (`definitions/connectors/<id>.toml`), hardware data the same for every
//! strategy on that connector. A face is rows of cells, each a pin number or a gap; the pins every
//! vehicle chart agrees on (supplies, grounds) are its fixed pins; which face a machine has is the
//! file's `applies` rule (processor and bank count), not a strategy name. Which pin carries which
//! of a strategy's signals is the ledger's (`[signals] <id>.connector`).

use crate::cpu::CpuKind;
use crate::toml::{Table, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The most pins a face may have, and the most face files a folder may hold.
pub const MAX_PINS: u16 = 256;
pub const MAX_FACES: usize = 16;

/// The kinds a fixed pin may be (each has its definition, `conn.<kind>`).
pub const FIXED_KINDS: [&str; 4] = ["kapwr", "vpwr", "vref", "ground"];

/// A pin every chart of the connector agrees on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedPin {
    pub pin: u16,
    /// `kapwr`, `vpwr`, `vref`, `ground`, ... (its definition is `conn.<kind>`).
    pub kind: String,
    pub label: String,
    pub src: String,
}

/// When a face applies: the processor and, if given, the image's bank counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applies {
    pub cpu: CpuKind,
    pub banks: Vec<usize>,
}

/// A connector face.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub id: String,
    pub name: String,
    pub pins: u16,
    pub applies: Vec<Applies>,
    /// Rows top to bottom, each cell a pin or a gap (`None`).
    pub rows: Vec<Vec<Option<u16>>>,
    pub fixed: Vec<FixedPin>,
    /// The layout's label and source (a face's rows are often INFERENCE).
    pub layout_label: String,
    pub layout_src: String,
}

/// Why a face file was not read.
#[derive(Debug)]
pub enum ConnectorError {
    Read { path: PathBuf, error: std::io::Error },
    Syntax { path: String, error: String },
    Invalid { path: String, what: String },
}

impl std::fmt::Display for ConnectorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectorError::Read { path, error } => write!(f, "{}: {error}", path.display()),
            ConnectorError::Syntax { path, error } => write!(f, "{path}: {error}"),
            ConnectorError::Invalid { path, what } => write!(f, "{path}: {what}"),
        }
    }
}

impl std::error::Error for ConnectorError {}

impl Face {
    /// Whether the face applies to a machine of `cpu` with `banks` banks.
    pub fn applies_to(&self, cpu: CpuKind, banks: usize) -> bool {
        self.applies.iter().any(|a| a.cpu == cpu && (a.banks.is_empty() || a.banks.contains(&banks)))
    }

    /// The fixed pin `pin`, if it is one.
    pub fn fixed_at(&self, pin: u16) -> Option<&FixedPin> {
        self.fixed.iter().find(|f| f.pin == pin)
    }

    /// Parses a face file's text (`path` names it in errors).
    pub fn parse(text: &str, path: &str) -> Result<Face, ConnectorError> {
        let bad = |what: String| ConnectorError::Invalid { path: path.to_string(), what };
        let t = crate::toml::parse_toml(text).map_err(|e| ConnectorError::Syntax { path: path.to_string(), error: e.to_string() })?;
        if t.get("schema").and_then(Value::as_str) != Some("connector") {
            return Err(bad("schema = \"connector\" is required".into()));
        }
        let s = |k: &str| t.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| bad(format!("{k} is a string")));
        let (id, name) = (s("id")?, s("name")?);
        let pins = t.get("pins").and_then(Value::as_int).filter(|&n| (1..=MAX_PINS as i64).contains(&n)).ok_or_else(|| bad(format!("pins is 1-{MAX_PINS}")))? as u16;
        let applies = match t.get("applies") {
            Some(Value::Array(a)) if !a.is_empty() => a
                .iter()
                .map(|v| {
                    let Value::Table(r) = v else { return Err(bad("applies is an array of { cpu, banks }".into())) };
                    let cpu = match r.get("cpu").and_then(Value::as_str) {
                        Some("8061") => CpuKind::I8061,
                        Some("8065") => CpuKind::I8065,
                        _ => return Err(bad("applies.cpu is \"8061\" or \"8065\"".into())),
                    };
                    let banks = match r.get("banks") {
                        None => Vec::new(),
                        Some(Value::Array(b)) => b.iter().map(|n| n.as_int().filter(|n| (1..=16).contains(n)).map(|n| n as usize).ok_or_else(|| bad("applies.banks are 1-16".into()))).collect::<Result<_, _>>()?,
                        Some(_) => return Err(bad("applies.banks is an array".into())),
                    };
                    Ok(Applies { cpu, banks })
                })
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(bad("applies is a non-empty array".into())),
        };
        let layout = match t.get("layout") {
            Some(Value::Table(l)) => l,
            _ => return Err(bad("layout = { label, src } is required".into())),
        };
        let field = |tb: &Table, k: &str, what: &str| tb.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| bad(format!("{what}.{k} is a string")));
        let (layout_label, layout_src) = (field(layout, "label", "layout")?, field(layout, "src", "layout")?);
        let rows = match t.get("rows") {
            Some(Value::Array(a)) if !a.is_empty() && a.len() <= pins as usize => a.iter().map(|r| r.as_str().ok_or_else(|| bad("rows are strings".into())).and_then(|r| parse_row(r, pins).map_err(bad))).collect::<Result<Vec<_>, _>>()?,
            _ => return Err(bad(format!("rows is an array of 1-{pins} strings"))),
        };
        // Every pin once.
        let mut seen = vec![false; pins as usize + 1];
        for p in rows.iter().flatten().flatten() {
            if *p == 0 || *p > pins || std::mem::replace(&mut seen[*p as usize], true) {
                return Err(bad(format!("pin {p} is outside 1-{pins} or in the rows twice")));
            }
        }
        if let Some(missing) = (1..=pins).find(|&p| !seen[p as usize]) {
            return Err(bad(format!("pin {missing} is in no row")));
        }
        let mut fixed = Vec::new();
        if let Some(v) = t.get("fixed") {
            let Value::Table(ft) = v else { return Err(bad("[fixed] is a table".into())) };
            for e in &ft.entries {
                let pin = e.key.parse::<u16>().ok().filter(|p| (1..=pins).contains(p)).ok_or_else(|| bad(format!("fixed.{} is a pin number 1-{pins}", e.key)))?;
                let Value::Table(f) = &e.value else { return Err(bad(format!("fixed.{pin} is {{ kind, label, src }}"))) };
                let w = format!("fixed.{pin}");
                let kind = field(f, "kind", &w)?;
                if !FIXED_KINDS.contains(&kind.as_str()) {
                    return Err(bad(format!("{w}.kind is one of {}", FIXED_KINDS.join(", "))));
                }
                if fixed.iter().any(|x: &FixedPin| x.pin == pin) {
                    return Err(bad(format!("{w} is given twice")));
                }
                fixed.push(FixedPin { pin, kind, label: field(f, "label", &w)?, src: field(f, "src", &w)? });
            }
        }
        Ok(Face { id, name, pins, applies, rows, fixed, layout_label, layout_src })
    }
}

/// One row: ranges `a-b` (either way round) joined by `,`, with `|` for a gap between them; every
/// pin within 1-`pins`, so a row holds at most `pins` pins and as many gaps as it has ranges.
fn parse_row(r: &str, pins: u16) -> Result<Vec<Option<u16>>, String> {
    let mut cells = Vec::new();
    for (i, part) in r.split('|').enumerate() {
        if i > 0 {
            cells.push(None);
        }
        for range in part.split(',') {
            let (a, b) = range.trim().split_once('-').ok_or_else(|| format!("row {r:?}: {range:?} is not a-b"))?;
            let (a, b): (u16, u16) = (a.trim().parse().map_err(|_| format!("row {r:?}: {a:?} is not a pin"))?, b.trim().parse().map_err(|_| format!("row {r:?}: {b:?} is not a pin"))?);
            if !(1..=pins).contains(&a) || !(1..=pins).contains(&b) {
                return Err(format!("row {r:?}: {range:?} is outside 1-{pins}"));
            }
            if cells.len() + usize::from(a.abs_diff(b)) >= 2 * usize::from(pins) {
                return Err(format!("row {r:?} holds more than the face's {pins} pins"));
            }
            if a <= b {
                cells.extend((a..=b).map(Some));
            } else {
                cells.extend((b..=a).rev().map(Some));
            }
        }
    }
    Ok(cells)
}

/// The faces of one `definitions/connectors/` folder: the folder (none found), the faces that read,
/// and why each other file did not.
#[derive(Debug, Default)]
pub struct FaceSet {
    pub folder: Option<PathBuf>,
    pub faces: Vec<Arc<Face>>,
    pub errors: Vec<ConnectorError>,
}

/// The `.toml` files of a folder, sorted.
fn face_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    files.sort();
    Ok(files)
}

/// The face files in the first `definitions/connectors/` folder holding any, up the folders from
/// each place in `near`, each read within the text bound; a file that does not read or parse, a
/// face id given twice, and files past [`MAX_FACES`] are errors beside the faces that did.
pub fn faces_near(near: &[&Path]) -> FaceSet {
    let dir = near
        .iter()
        .flat_map(|n| n.ancestors())
        .flat_map(|a| [a.join("emulator/definitions/connectors"), a.join("definitions/connectors")])
        .find(|p| face_files(p).is_ok_and(|f| !f.is_empty()));
    let Some(dir) = dir else { return FaceSet::default() };
    let mut set = FaceSet { folder: Some(dir.clone()), ..FaceSet::default() };
    let files = match face_files(&dir) {
        Ok(f) => f,
        Err(error) => {
            set.errors.push(ConnectorError::Read { path: dir, error });
            return set;
        }
    };
    for (i, path) in files.into_iter().enumerate() {
        let name = path.display().to_string();
        if i >= MAX_FACES {
            set.errors.push(ConnectorError::Invalid { path: name, what: format!("past the first {MAX_FACES} face files: not read") });
            continue;
        }
        match crate::bounded::read_text(&path, crate::bounded::MAX_TEXT_BYTES) {
            Ok(text) => match Face::parse(&text, &name) {
                Ok(f) if set.faces.iter().any(|g| g.id == f.id) => set.errors.push(ConnectorError::Invalid { path: name, what: format!("face id {:?} is another file's", f.id) }),
                Ok(f) => set.faces.push(Arc::new(f)),
                Err(e) => set.errors.push(e),
            },
            Err(error) => set.errors.push(ConnectorError::Read { path, error }),
        }
    }
    set
}

/// The face for a machine of `cpu` with `banks` banks: the first that applies.
pub fn face_for(faces: &[Arc<Face>], cpu: CpuKind, banks: usize) -> Option<Arc<Face>> {
    faces.iter().find(|f| f.applies_to(cpu, banks)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FACE: &str = "schema = \"connector\"\nid = \"t\"\nname = \"Test\"\npins = 6\napplies = [{ cpu = \"8061\" }]\nlayout = { label = \"FACT\", src = \"x\" }\nrows = [\"6-4\", \"1-2|3-3\"]\n[fixed]\n1 = { kind = \"ground\", label = \"FACT\", src = \"x\" }\n";

    #[test]
    fn a_face_parses_with_every_pin_once() {
        let f = Face::parse(FACE, "t").unwrap();
        assert_eq!(f.rows, vec![vec![Some(6), Some(5), Some(4)], vec![Some(1), Some(2), None, Some(3)]]);
        assert_eq!(f.fixed_at(1).map(|p| p.kind.as_str()), Some("ground"));
        assert!(f.applies_to(CpuKind::I8061, 1) && !f.applies_to(CpuKind::I8065, 4));
        assert!(Face::parse(&FACE.replace("\"6-4\"", "\"6-5\""), "t").unwrap_err().to_string().contains("pin 4 is in no row"));
        assert!(Face::parse(&FACE.replace("\"6-4\"", "\"6-3\""), "t").unwrap_err().to_string().contains("in the rows twice"));
        assert!(Face::parse(&FACE.replace("1 = {", "7 = {"), "t").unwrap_err().to_string().contains("fixed.7"));
        // Fable's V4h review: a range is checked before it is expanded, and kinds are known.
        assert!(Face::parse(&FACE.replace("\"6-4\"", "\"1-65535\""), "t").unwrap_err().to_string().contains("outside 1-6"));
        assert!(Face::parse(&FACE.replace("\"6-4\"", "\"6-1,6-1,6-1\""), "t").unwrap_err().to_string().contains("more than the face's 6 pins"));
        assert!(Face::parse(&FACE.replace("\"ground\"", "\"earth\""), "t").unwrap_err().to_string().contains("kind is one of"));
    }
}

#[cfg(test)]
mod files {
    use super::*;

    /// V4h: the repository's two faces load, each pin once, and the processor and bank count
    /// choose between them: an 8061 or a single-bank 8065 the 60-pin, a multi-bank 8065 the
    /// 104-pin.
    #[test]
    fn the_definitions_faces_load_and_choose_by_kind() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let set = faces_near(&[here]);
        assert!(set.errors.is_empty() && set.folder.is_some(), "{set:?}");
        let faces = set.faces;
        let id = |cpu, banks| face_for(&faces, cpu, banks).map(|f| f.id.clone());
        assert_eq!(id(CpuKind::I8061, 1).as_deref(), Some("eec-iv-60"));
        assert_eq!(id(CpuKind::I8065, 1).as_deref(), Some("eec-iv-60"));
        assert_eq!(id(CpuKind::I8065, 4).as_deref(), Some("eec-v-104"));
        assert_eq!(id(CpuKind::I8065, 2).as_deref(), Some("eec-v-104"));
        let v = face_for(&faces, CpuKind::I8065, 4).unwrap();
        assert_eq!((v.pins, v.rows.len(), v.fixed_at(55).map(|p| p.kind.as_str())), (104, 4, Some("kapwr")));
    }
}
