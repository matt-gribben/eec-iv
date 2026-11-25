//! A ROM or RAM address, optionally banked: one type for the ledger, the session and the bench
//! (EEC-V build plan V3a, T1). `bank` is `None` for the plain 64 KB address space (an 8061
//! image, or an 8065 image's boot bank and common RAM) and `Some(b)` for 8065 bank `b`
//! (`1:0x2132`). On an 8061 only bank 8 exists, and it is the plain space.

use std::fmt;

/// Banks an 8065 can select (BANK0-BANK15; HWREF §6-5.13).
pub const MAX_BANK: u8 = 15;

/// An address, optionally in an 8065 bank (`8:0x2155`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Addr {
    pub bank: Option<u8>,
    pub addr: u16,
}

/// Why an address string does not parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AddrError {
    /// The part before `:` is not a bank number 0-15.
    BadBank(String),
    /// Not written `0xHHHH` (the ledger's canonical form).
    NotCanonical(String),
    /// Not a hex or decimal number 0-0xFFFF.
    BadNumber(String),
}

impl fmt::Display for AddrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddrError::BadBank(s) => write!(f, "bad bank in address {s:?} (a bank is 0-{MAX_BANK})"),
            AddrError::NotCanonical(s) => write!(f, "address {s:?} is not written 0xHHHH (four uppercase hex digits)"),
            AddrError::BadNumber(s) => write!(f, "address {s:?} is not a number 0x0000-0xFFFF, optionally after <bank>:"),
        }
    }
}

impl std::error::Error for AddrError {}

impl From<AddrError> for String {
    fn from(e: AddrError) -> String {
        e.to_string()
    }
}

impl Addr {
    /// An address in the plain space.
    pub const fn plain(addr: u16) -> Addr {
        Addr { bank: None, addr }
    }

    /// An address in 8065 bank `bank`.
    pub const fn banked(bank: u8, addr: u16) -> Addr {
        Addr { bank: Some(bank), addr }
    }

    fn split(s: &str) -> Result<(Option<u8>, &str), AddrError> {
        match s.split_once(':') {
            Some((b, a)) => match b.trim().parse::<u8>() {
                Ok(n) if n <= MAX_BANK => Ok((Some(n), a.trim())),
                _ => Err(AddrError::BadBank(s.to_string())),
            },
            None => Ok((None, s.trim())),
        }
    }

    /// Parses the ledger's canonical spelling: `0x` and four uppercase hex digits, optionally
    /// after `<bank>:`.
    pub fn parse(s: &str) -> Result<Addr, AddrError> {
        let (bank, a) = Addr::split(s)?;
        let hex = a.strip_prefix("0x").ok_or_else(|| AddrError::NotCanonical(s.to_string()))?;
        if hex.len() != 4 || !hex.chars().all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c)) {
            return Err(AddrError::NotCanonical(s.to_string()));
        }
        Ok(Addr { bank, addr: u16::from_str_radix(hex, 16).expect("four hex digits") })
    }

    /// Parses what a person types: `1:2132`, `1:0x2132`, `0x2132` or `2132` (hex, any case), or
    /// a decimal number with a `#` (`#8498`).
    pub fn parse_loose(s: &str) -> Result<Addr, AddrError> {
        let (bank, a) = Addr::split(s)?;
        let bad = || AddrError::BadNumber(s.to_string());
        let addr = match a.strip_prefix('#') {
            Some(d) => d.parse::<u16>().map_err(|_| bad())?,
            None => {
                let h = a.strip_prefix("0x").or_else(|| a.strip_prefix("0X")).unwrap_or(a);
                if h.is_empty() || h.len() > 4 {
                    return Err(bad());
                }
                u16::from_str_radix(h, 16).map_err(|_| bad())?
            }
        };
        Ok(Addr { bank, addr })
    }

    /// The same location `n` bytes on, in the same bank.
    pub fn offset(self, n: u16) -> Addr {
        Addr { bank: self.bank, addr: self.addr.wrapping_add(n) }
    }
}

impl From<u16> for Addr {
    fn from(addr: u16) -> Addr {
        Addr::plain(addr)
    }
}

impl fmt::Display for Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.bank {
            Some(b) => write!(f, "{b}:0x{:04X}", self.addr),
            None => write!(f, "0x{:04X}", self.addr),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_and_loose_spellings() {
        assert_eq!(Addr::parse("1:0x2132"), Ok(Addr::banked(1, 0x2132)));
        assert_eq!(Addr::parse("0x2132"), Ok(Addr::plain(0x2132)));
        assert!(matches!(Addr::parse("1:0x21ab"), Err(AddrError::NotCanonical(_))));
        assert!(matches!(Addr::parse("16:0x2132"), Err(AddrError::BadBank(_))));
        assert_eq!(Addr::parse_loose("9:ff06"), Ok(Addr::banked(9, 0xFF06)));
        assert_eq!(Addr::parse_loose("#8498"), Ok(Addr::plain(0x2132)));
        assert!(Addr::parse_loose("1:12345").is_err());
        assert_eq!(Addr::banked(8, 0x2155).to_string(), "8:0x2155");
        assert_eq!(Addr::plain(0x9574).to_string(), "0x9574");
    }
}
