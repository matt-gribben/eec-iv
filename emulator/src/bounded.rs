//! Bounded reads at the program's edges (AGENTS.md "Bounded I/O and parsing"): every file a
//! front end opens and every request line it reads has a size limit, so a wrong path (a
//! device, a huge log) or a runaway client cannot exhaust memory.

use std::fmt;
use std::io::{self, BufRead, Read};
use std::path::Path;

/// The largest ROM image a front end opens: 1 MiB (the largest supported image is 256 KB).
pub const MAX_IMAGE_BYTES: u64 = 1 << 20;
/// The largest text file (ledger, routine, settings, command log, script): 16 MiB.
pub const MAX_TEXT_BYTES: u64 = 16 << 20;
/// The longest request line a front end reads: 1 MiB.
pub const MAX_LINE_BYTES: usize = 1 << 20;

/// A file over its limit.
#[derive(Debug)]
pub struct TooLarge {
    pub limit: u64,
}

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the file is larger than {} bytes", self.limit)
    }
}

impl std::error::Error for TooLarge {}

/// Reads at most `limit` bytes of `path`; a longer file is an `InvalidData` error naming the
/// limit (nothing past it is read).
pub fn read_file(path: impl AsRef<Path>, limit: u64) -> io::Result<Vec<u8>> {
    let f = std::fs::File::open(path)?;
    let mut out = Vec::new();
    f.take(limit + 1).read_to_end(&mut out)?;
    if out.len() as u64 > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, TooLarge { limit }));
    }
    Ok(out)
}

/// [`read_file`] as UTF-8 text.
pub fn read_text(path: impl AsRef<Path>, limit: u64) -> io::Result<String> {
    String::from_utf8(read_file(path, limit)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// [`read_file`] at [`MAX_IMAGE_BYTES`] (images and signatures).
pub fn read_file_max(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    read_file(path, MAX_IMAGE_BYTES)
}

/// [`read_text`] at [`MAX_TEXT_BYTES`] (ledgers and other text files).
pub fn read_text_max(path: impl AsRef<Path>) -> io::Result<String> {
    read_text(path, MAX_TEXT_BYTES)
}

/// One line read by [`read_line`].
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// The input ended.
    End,
    /// A line (without its ending) of at most the limit, in `buf`.
    Read,
    /// A line longer than the limit: it was consumed up to its end and dropped.
    TooLong,
}

/// Reads the next line into `buf` (cleared first, line ending dropped), keeping at most `limit`
/// bytes; a longer line is read through to its newline and reported as [`Line::TooLong`].
pub fn read_line(input: &mut impl BufRead, buf: &mut Vec<u8>, limit: usize) -> io::Result<Line> {
    buf.clear();
    let mut too_long = false;
    let mut any = false;
    loop {
        let chunk = input.fill_buf()?;
        if chunk.is_empty() {
            break;
        }
        any = true;
        let (take, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        if !too_long {
            let room = (limit + 2).saturating_sub(buf.len());
            buf.extend_from_slice(&chunk[..take.min(room)]);
            if buf.len() > limit + 1 || (buf.len() > limit && !buf.ends_with(b"\n")) {
                too_long = true;
                buf.clear();
            }
        }
        input.consume(take);
        if done {
            break;
        }
    }
    if !any {
        return Ok(Line::End);
    }
    if too_long {
        return Ok(Line::TooLong);
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    Ok(Line::Read)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_over_the_limit_are_consumed_and_flagged() {
        let mut input = io::Cursor::new(b"short\r\nthis line is too long\nok".to_vec());
        let mut buf = Vec::new();
        assert_eq!(read_line(&mut input, &mut buf, 8).unwrap(), Line::Read);
        assert_eq!(buf, b"short");
        assert_eq!(read_line(&mut input, &mut buf, 8).unwrap(), Line::TooLong);
        assert_eq!(read_line(&mut input, &mut buf, 8).unwrap(), Line::Read);
        assert_eq!(buf, b"ok");
        assert_eq!(read_line(&mut input, &mut buf, 8).unwrap(), Line::End);
        // A line of exactly the limit fits.
        let mut input = io::Cursor::new(b"12345678\n".to_vec());
        assert_eq!(read_line(&mut input, &mut buf, 8).unwrap(), Line::Read);
        assert_eq!(buf, b"12345678");
    }

    #[test]
    fn files_over_the_limit_are_refused() {
        let p = std::env::temp_dir().join(format!("bounded-{}.bin", std::process::id()));
        std::fs::write(&p, [0u8; 10]).unwrap();
        assert_eq!(read_file(&p, 10).unwrap().len(), 10);
        let e = read_file(&p, 9).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        assert!(e.to_string().contains("larger than 9 bytes"), "{e}");
        std::fs::remove_file(&p).unwrap();
    }
}
