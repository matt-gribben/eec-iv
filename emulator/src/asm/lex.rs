//! Lexer for one source line (`docs/plans/assembler.md` §3).

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tok {
    /// A name: mnemonic, directive (leading `.`), label, register (`R30`), `.` (here).
    Ident(String),
    Num(i64),
    Str(Vec<u8>),
    Comma,
    LBrack,
    RBrack,
    LParen,
    RParen,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Shl,
    Shr,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Hash,
    At,
    Colon,
    Eq,
}

/// Why a line did not lex.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LexError {
    BadNumber(String),
    UnterminatedString,
    BadEscape(char),
    BadChar(char),
}

fn ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '.'
}

fn ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

/// Parse a number token's text: `123`, `0x7B`, `7Bh`, `0b101`, with `_` separators.
pub fn number(text: &str) -> Result<i64, LexError> {
    let t: String = text.chars().filter(|&c| c != '_').collect();
    let lower = t.to_ascii_lowercase();
    let (digits, radix) = if let Some(h) = lower.strip_prefix("0x") {
        (h.to_string(), 16)
    } else if let Some(h) = lower.strip_suffix('h') {
        (h.to_string(), 16)
    } else if let Some(b) = lower.strip_prefix("0b") {
        (b.to_string(), 2)
    } else {
        (lower.clone(), 10)
    };
    if digits.is_empty() {
        return Err(LexError::BadNumber(text.to_string()));
    }
    i64::from_str_radix(&digits, radix).map_err(|_| LexError::BadNumber(text.to_string()))
}

fn escape(chars: &mut std::iter::Peekable<std::str::Chars>) -> Result<u8, LexError> {
    let c = chars.next().ok_or(LexError::UnterminatedString)?;
    Ok(match c {
        'n' => b'\n',
        'r' => b'\r',
        't' => b'\t',
        '0' => 0,
        '\\' => b'\\',
        '\'' => b'\'',
        '"' => b'"',
        'x' => {
            let h: String = [chars.next(), chars.next()].into_iter().flatten().collect();
            u8::from_str_radix(&h, 16).map_err(|_| LexError::BadEscape('x'))?
        }
        c => return Err(LexError::BadEscape(c)),
    })
}

/// Lex one line; a `;` outside a string or character ends it.
pub fn lex(line: &str) -> Result<Vec<Tok>, LexError> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if c == ';' {
            break;
        }
        if c.is_ascii_digit() {
            let mut s = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_alphanumeric() || d == '_' {
                    s.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Num(number(&s)?));
            continue;
        }
        if c == '$' {
            chars.next();
            let mut s = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_hexdigit() || d == '_' {
                    s.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Num(number(&format!("0x{s}"))?));
            continue;
        }
        if ident_start(c) {
            let mut s = String::new();
            while let Some(&d) = chars.peek() {
                if ident_char(d) {
                    s.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Ident(s));
            continue;
        }
        chars.next();
        let tok = match c {
            '"' => {
                let mut s = Vec::new();
                loop {
                    match chars.next() {
                        None => return Err(LexError::UnterminatedString),
                        Some('"') => break,
                        Some('\\') => s.push(escape(&mut chars)?),
                        Some(ch) => {
                            let mut buf = [0u8; 4];
                            s.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                    }
                }
                Tok::Str(s)
            }
            '\'' => {
                let v = match chars.next() {
                    None => return Err(LexError::UnterminatedString),
                    Some('\\') => escape(&mut chars)? as i64,
                    Some(ch) if ch.is_ascii() => ch as i64,
                    Some(ch) => return Err(LexError::BadChar(ch)),
                };
                if chars.next() != Some('\'') {
                    return Err(LexError::UnterminatedString);
                }
                Tok::Num(v)
            }
            ',' => Tok::Comma,
            '[' => Tok::LBrack,
            ']' => Tok::RBrack,
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            '+' => Tok::Plus,
            '-' => Tok::Minus,
            '*' => Tok::Star,
            '/' => Tok::Slash,
            '%' => Tok::Percent,
            '&' => Tok::Amp,
            '|' => Tok::Pipe,
            '^' => Tok::Caret,
            '~' => Tok::Tilde,
            '#' => Tok::Hash,
            '@' => Tok::At,
            ':' => Tok::Colon,
            '=' => Tok::Eq,
            '<' if chars.peek() == Some(&'<') => {
                chars.next();
                Tok::Shl
            }
            '>' if chars.peek() == Some(&'>') => {
                chars.next();
                Tok::Shr
            }
            c => return Err(LexError::BadChar(c)),
        };
        out.push(tok);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(number("123"), Ok(123));
        assert_eq!(number("0x7B"), Ok(0x7B));
        assert_eq!(number("7Bh"), Ok(0x7B));
        assert_eq!(number("0FFh"), Ok(0xFF));
        assert_eq!(number("0b0111_1011"), Ok(0x7B));
        assert!(number("12z").is_err());
    }

    #[test]
    fn line() {
        let t = lex("lab: ldw R30,[R32+0x10] ; c").unwrap();
        assert_eq!(t[0], Tok::Ident("lab".into()));
        assert_eq!(t[1], Tok::Colon);
        assert_eq!(t.len(), 10);
        assert_eq!(lex("'A' $1f \"a;b\"").unwrap(), vec![Tok::Num(65), Tok::Num(0x1F), Tok::Str(b"a;b".to_vec())]);
    }
}
