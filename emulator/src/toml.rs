//! The TOML subset shared by the engine definitions (`defs`) and the strategy ledgers
//! (`ledger`): `[a.b]` headers, bare and basic-string keys, basic strings with the escapes
//! `\" \\ \n \t \r \uXXXX`, decimal integers and floats, booleans, arrays (which may span lines
//! and nest), single-line inline tables, and `#` comments. Dates, multi-line and literal strings,
//! hex/octal/binary integers, dotted keys and arrays of tables are refused with the line named.
//!
//! This module uses only `std`.

use std::fmt;

/// A parsed TOML value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Array(Vec<Value>),
    Table(Table),
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// A flat numeric array.
    pub fn as_f64_vec(&self) -> Option<Vec<f64>> {
        match self {
            Value::Array(a) => a.iter().map(Value::as_f64).collect(),
            _ => None,
        }
    }

    /// The value's type, as refusals name it.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Str(_) => "string",
            Value::Int(_) => "integer",
            Value::Float(_) => "float",
            Value::Bool(_) => "boolean",
            Value::Array(_) => "array",
            Value::Table(_) => "table",
        }
    }
}

/// One `key = value` (or sub-table) with where it was written.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    /// Written as a quoted key.
    pub quoted: bool,
    pub value: Value,
    /// 1-based source line.
    pub line: usize,
}

/// A table in file order. Keys are unique.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub entries: Vec<Entry>,
    /// Defined by its own `[header]` (a second header for it is an error).
    explicit: bool,
    /// Written as an inline `{ … }` table.
    inline: bool,
}

impl Table {
    /// An empty table.
    pub const fn new() -> Table {
        Table { entries: Vec::new(), explicit: false, inline: false }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|e| e.key == key).map(|e| &e.value)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.entries.iter_mut().find(|e| e.key == key).map(|e| &mut e.value)
    }

    pub fn is_inline(&self) -> bool {
        self.inline
    }

    /// An inline table (`{ k = v, … }`) of these entries, in this order.
    pub fn inline_of(entries: Vec<(String, Value)>) -> Table {
        let entries = entries.into_iter().map(|(key, value)| Entry { quoted: !is_bare_key(&key), key, value, line: 0 }).collect();
        Table { entries, explicit: false, inline: true }
    }
}

/// Whether `key` can be written bare (`[A-Za-z0-9_-]+`).
pub fn is_bare_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// Equality of values as written: the same keys, order and values, whatever lines they were on.
pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_value(p, q)),
        (Value::Table(x), Value::Table(y)) => {
            x.entries.len() == y.entries.len() && x.entries.iter().zip(&y.entries).all(|(p, q)| p.key == q.key && same_value(&p.value, &q.value))
        }
        _ => a == b,
    }
}

/// A TOML basic string.
pub fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if c.is_control() => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// A key as written: bare when it can be.
pub fn key_text(key: &str) -> String {
    if is_bare_key(key) { key.to_string() } else { quote(key) }
}

/// A value written back as TOML: floats keep a decimal point, tables are inline, and an array of
/// arrays or inline tables longer than 100 characters wraps (arrays several to a line, tables one
/// to a line), each line indented two spaces and ending in a comma.
pub fn value_text(v: &Value) -> String {
    match v {
        Value::Str(s) => quote(s),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => {
            let s = f.to_string();
            if s.contains(['.', 'e', 'E']) || !f.is_finite() { s } else { s + ".0" }
        }
        Value::Bool(b) => b.to_string(),
        Value::Array(a) => {
            let items: Vec<String> = a.iter().map(value_text).collect();
            let one = format!("[{}]", items.join(", "));
            let tables = !a.is_empty() && a.iter().all(|x| matches!(x, Value::Table(_)));
            let arrays = !a.is_empty() && a.iter().all(|x| matches!(x, Value::Array(_)));
            if one.len() <= 100 || !(tables || arrays) {
                return one;
            }
            let mut o = String::from("[\n");
            let mut row = String::new();
            for it in items {
                if !row.is_empty() && (tables || row.len() + it.len() + 2 > 100) {
                    o.push_str("  ");
                    o.push_str(row.trim_end());
                    o.push('\n');
                    row.clear();
                }
                row.push_str(&it);
                row.push_str(", ");
            }
            if !row.is_empty() {
                o.push_str("  ");
                o.push_str(row.trim_end());
                o.push('\n');
            }
            o.push(']');
            o
        }
        Value::Table(t) if t.entries.is_empty() => "{}".into(),
        Value::Table(t) => {
            let kv: Vec<String> = t.entries.iter().map(|e| format!("{} = {}", if e.quoted { quote(&e.key) } else { e.key.clone() }, value_text(&e.value))).collect();
            format!("{{ {} }}", kv.join(", "))
        }
    }
}

/// One statement of a file, with the 1-based lines it spans.
#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    Header { path: Vec<String>, line: usize },
    Key { key: String, quoted: bool, value: Value, first: usize, last: usize },
}

/// The statements of a file in order (what [`parse_toml`] builds its tree from). Only syntax is
/// checked: a key defined twice is the tree's concern.
pub fn statements(src: &str) -> Result<Vec<Statement>, ParseError> {
    if src.len() > MAX_SOURCE_BYTES {
        return Err(ParseError { line: 1, msg: format!("the file is larger than {MAX_SOURCE_BYTES} bytes") });
    }
    let mut p = Parser { s: src.as_bytes(), i: 0, line: 1, depth: 0 };
    let mut out = Vec::new();
    loop {
        p.skip_ws_nl();
        let Some(c) = p.peek() else { break };
        let line = p.line;
        if c == b'[' {
            let path = p.header()?;
            p.end_of_line()?;
            out.push(Statement::Header { path, line });
            continue;
        }
        let (key, quoted) = p.key()?;
        p.skip_ws();
        if p.peek() != Some(b'=') {
            return p.err(format!("expected '=' after '{key}'"));
        }
        p.i += 1;
        p.skip_ws();
        let value = p.value()?;
        let last = p.line;
        p.end_of_line()?;
        out.push(Statement::Key { key, quoted, value, first: line, last });
    }
    Ok(out)
}

/// A syntax error, with the 1-based line.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}

/// The deepest nesting of arrays and inline tables a file may have (AGENTS.md: recursion
/// depth limits in parsers). The ledgers nest two deep.
pub const MAX_DEPTH: usize = 32;

/// The largest file [`parse_toml`] parses: 16 MiB.
pub const MAX_SOURCE_BYTES: usize = 16 << 20;

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    line: usize,
    /// Arrays and inline tables open around the current value.
    depth: usize,
}

impl<'a> Parser<'a> {
    fn err<T>(&self, msg: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError { line: self.line, msg: msg.into() })
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn peek_at(&self, k: usize) -> Option<u8> {
        self.s.get(self.i + k).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\t' || c == b'\r' {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn skip_comment(&mut self) {
        if self.peek() == Some(b'#') {
            while let Some(c) = self.peek() {
                if c == b'\n' {
                    break;
                }
                self.i += 1;
            }
        }
    }

    /// Whitespace, comments and newlines (inside arrays and between statements).
    fn skip_ws_nl(&mut self) {
        loop {
            self.skip_ws();
            self.skip_comment();
            if self.peek() == Some(b'\n') {
                self.i += 1;
                self.line += 1;
            } else {
                break;
            }
        }
    }

    /// After a statement: optional whitespace and comment, then a newline or the end.
    fn end_of_line(&mut self) -> Result<(), ParseError> {
        self.skip_ws();
        self.skip_comment();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.i += 1;
                self.line += 1;
                Ok(())
            }
            Some(c) => self.err(format!("unexpected '{}' after the value", c as char)),
        }
    }

    fn bare_key_char(c: u8) -> bool {
        c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
    }

    /// One key segment: bare or a basic string.
    fn key(&mut self) -> Result<(String, bool), ParseError> {
        match self.peek() {
            Some(b'"') => Ok((self.basic_string()?, true)),
            Some(b'\'') => self.err("literal (single-quoted) strings are not supported"),
            Some(c) if Self::bare_key_char(c) => {
                let start = self.i;
                while matches!(self.peek(), Some(c) if Self::bare_key_char(c)) {
                    self.i += 1;
                }
                Ok((String::from_utf8_lossy(&self.s[start..self.i]).into_owned(), false))
            }
            _ => self.err("expected a key"),
        }
    }

    fn basic_string(&mut self) -> Result<String, ParseError> {
        if self.peek_at(1) == Some(b'"') && self.peek_at(2) == Some(b'"') {
            return self.err("multi-line strings are not supported");
        }
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            match self.peek() {
                None | Some(b'\n') => return self.err("unterminated string"),
                Some(b'"') => {
                    self.i += 1;
                    break;
                }
                Some(b'\\') => {
                    let e = self.peek_at(1);
                    self.i += 2;
                    match e {
                        Some(b'"') => out.push(b'"'),
                        Some(b'\\') => out.push(b'\\'),
                        Some(b'n') => out.push(b'\n'),
                        Some(b't') => out.push(b'\t'),
                        Some(b'r') => out.push(b'\r'),
                        Some(b'u') => {
                            let hex = self.s.get(self.i..self.i + 4).unwrap_or(&[]);
                            let code = std::str::from_utf8(hex).ok().and_then(|h| u32::from_str_radix(h, 16).ok());
                            match code.and_then(char::from_u32) {
                                Some(ch) => {
                                    let mut buf = [0u8; 4];
                                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                                    self.i += 4;
                                }
                                None => return self.err("bad \\u escape"),
                            }
                        }
                        _ => return self.err("unsupported escape in string"),
                    }
                }
                Some(c) => {
                    out.push(c);
                    self.i += 1;
                }
            }
        }
        String::from_utf8(out).or_else(|_| self.err("string is not UTF-8"))
    }

    fn value(&mut self) -> Result<Value, ParseError> {
        match self.peek() {
            Some(b'"') => Ok(Value::Str(self.basic_string()?)),
            Some(b'\'') => self.err("literal (single-quoted) strings are not supported"),
            Some(b'{' | b'[') if self.depth >= MAX_DEPTH => self.err(format!("arrays and inline tables nest more than {MAX_DEPTH} deep")),
            Some(b'{') => {
                self.depth += 1;
                let v = self.inline_table();
                self.depth -= 1;
                v
            }
            Some(b'[') => {
                self.depth += 1;
                let v = self.array();
                self.depth -= 1;
                v
            }
            Some(b't') | Some(b'f') => {
                let start = self.i;
                while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
                    self.i += 1;
                }
                match &self.s[start..self.i] {
                    b"true" => Ok(Value::Bool(true)),
                    b"false" => Ok(Value::Bool(false)),
                    _ => self.err("expected a value"),
                }
            }
            Some(c) if c.is_ascii_digit() || c == b'+' || c == b'-' || c == b'.' => self.number(),
            _ => self.err("expected a value"),
        }
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.' | b'_' | b':')) {
            self.i += 1;
        }
        let tok: String = String::from_utf8_lossy(&self.s[start..self.i]).replace('_', "");
        let digits = tok.trim_start_matches(['+', '-']);
        let date_like = digits.len() > 4 && digits.as_bytes()[..4].iter().all(u8::is_ascii_digit) && digits.as_bytes()[4] == b'-';
        if tok.contains(':') || date_like {
            return self.err(format!("dates and times are not supported ('{tok}')"));
        }
        if digits.starts_with("0x") || digits.starts_with("0o") || digits.starts_with("0b") {
            return self.err(format!("only decimal numbers are supported ('{tok}')"));
        }
        if !digits.starts_with(|c: char| c.is_ascii_digit()) {
            return self.err(format!("not a number: '{tok}'"));
        }
        if !tok.contains(['.', 'e', 'E']) {
            if let Ok(i) = tok.parse::<i64>() {
                return Ok(Value::Int(i));
            }
        }
        match tok.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(Value::Float(f)),
            _ => self.err(format!("not a number: '{tok}'")),
        }
    }

    fn array(&mut self) -> Result<Value, ParseError> {
        self.i += 1;
        let mut out = Vec::new();
        loop {
            self.skip_ws_nl();
            if self.peek() == Some(b']') {
                self.i += 1;
                return Ok(Value::Array(out));
            }
            out.push(self.value()?);
            self.skip_ws_nl();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b']') => {}
                _ => return self.err("expected ',' or ']' in array"),
            }
        }
    }

    fn inline_table(&mut self) -> Result<Value, ParseError> {
        self.i += 1;
        let mut t = Table { inline: true, ..Table::default() };
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Value::Table(t));
        }
        loop {
            self.skip_ws();
            if matches!(self.peek(), Some(b'\n') | None) {
                return self.err("inline tables must be on one line");
            }
            let line = self.line;
            let (key, quoted) = self.key()?;
            self.skip_ws();
            if self.peek() == Some(b'.') {
                return self.err("dotted keys inside inline tables are not supported");
            }
            if self.peek() != Some(b'=') {
                return self.err(format!("expected '=' after '{key}'"));
            }
            self.i += 1;
            self.skip_ws();
            if self.peek() == Some(b'\n') {
                return self.err("inline tables must be on one line");
            }
            let value = self.value()?;
            if t.get(&key).is_some() {
                return self.err(format!("duplicate key '{key}'"));
            }
            t.entries.push(Entry { key, quoted, value, line });
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Value::Table(t));
                }
                Some(b'\n') | None => return self.err("inline tables must be on one line"),
                _ => return self.err("expected ',' or '}' in inline table"),
            }
        }
    }

    fn header(&mut self) -> Result<Vec<String>, ParseError> {
        self.i += 1;
        if self.peek() == Some(b'[') {
            return self.err("arrays of tables ([[…]]) are not supported");
        }
        let mut path = Vec::new();
        loop {
            self.skip_ws();
            path.push(self.key()?.0);
            self.skip_ws();
            match self.peek() {
                Some(b'.') => self.i += 1,
                Some(b']') => {
                    self.i += 1;
                    return Ok(path);
                }
                _ => return self.err("expected '.' or ']' in table header"),
            }
        }
    }
}

/// Walk to (creating) the table at `path` under `root`.
fn table_at<'t>(root: &'t mut Table, path: &[String], line: usize) -> Result<&'t mut Table, ParseError> {
    let mut cur = root;
    for seg in path {
        if cur.get(seg).is_none() {
            cur.entries.push(Entry { key: seg.clone(), quoted: false, value: Value::Table(Table::default()), line });
        }
        cur = match cur.get_mut(seg) {
            Some(Value::Table(t)) if !t.inline => t,
            _ => return Err(ParseError { line, msg: format!("'{seg}' is already a value, not a table") }),
        };
    }
    Ok(cur)
}

/// Parse the TOML subset. The first syntax error ends the parse.
pub fn parse_toml(src: &str) -> Result<Table, ParseError> {
    if src.len() > MAX_SOURCE_BYTES {
        return Err(ParseError { line: 1, msg: format!("the file is larger than {MAX_SOURCE_BYTES} bytes") });
    }
    let mut p = Parser { s: src.as_bytes(), i: 0, line: 1, depth: 0 };
    let mut root = Table { explicit: true, ..Table::default() };
    let mut current: Vec<String> = Vec::new();
    loop {
        p.skip_ws_nl();
        let Some(c) = p.peek() else { break };
        let line = p.line;
        if c == b'[' {
            let path = p.header()?;
            p.end_of_line()?;
            let t = table_at(&mut root, &path, line)?;
            if t.explicit {
                return Err(ParseError { line, msg: format!("table [{}] defined twice", path.join(".")) });
            }
            t.explicit = true;
            current = path;
            continue;
        }
        let (key, quoted) = p.key()?;
        p.skip_ws();
        if p.peek() == Some(b'.') {
            return p.err("dotted keys are not supported; use a [table] header or a quoted key");
        }
        if p.peek() != Some(b'=') {
            return p.err(format!("expected '=' after '{key}'"));
        }
        p.i += 1;
        p.skip_ws();
        let value = p.value()?;
        p.end_of_line()?;
        let t = table_at(&mut root, &current, line)?;
        if t.get(&key).is_some() {
            return Err(ParseError { line, msg: format!("duplicate key '{key}'") });
        }
        t.entries.push(Entry { key, quoted, value, line });
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nesting_past_the_depth_limit_is_refused() {
        let ok = format!("a = {}1{}\n", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        assert!(parse_toml(&ok).is_ok());
        let deep = format!("a = {}1{}\n", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        let e = parse_toml(&deep).unwrap_err();
        assert!(e.msg.contains("nest more than 32 deep"), "{}", e.msg);
        // A hostile depth stops at the limit instead of overflowing the stack.
        assert!(parse_toml(&format!("a = {}", "[".repeat(100_000))).is_err());
    }
}
