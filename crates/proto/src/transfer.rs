//! The interposer-log schema and its (dependency-free) JSONL reader.
//!
//! This module is the Rust side of the contract described in `docs/protocol.md`
//! under "interposer log": one JSON object per line with `t`, `api`, `dir`,
//! `ep`, `len`, `ret`, `status`, `hex`. The parser is a strict subset of JSON —
//! enough for the fixed shape the shim emits, and nothing else.

use std::path::Path;

/// Direction of a transfer, as emitted by the shim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    In,
    Out,
}

impl Dir {
    pub fn from_str(s: &str) -> Option<Dir> {
        match s {
            "in" => Some(Dir::In),
            "out" => Some(Dir::Out),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Dir::In => "in",
            Dir::Out => "out",
        }
    }
}

/// One interposer-log line: a single USB transfer attributed to an API call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    /// Monotonic timestamp in nanoseconds.
    pub t: u64,
    /// Walabot API call that caused this transfer, if any.
    pub api: Option<String>,
    pub dir: Dir,
    /// Endpoint number as passed to libusb (bit 7 set means IN; step 0 for control).
    pub ep: u8,
    /// Requested length.
    pub len: u32,
    /// The wrapped function's return value.
    pub ret: i32,
    /// Bytes actually transferred (0 on error).
    pub status: i32,
    /// First 32 bytes of the payload, lowercase hex, possibly empty.
    pub hex: String,
}

impl Transfer {
    /// Total bytes actually transferred (0 on error).
    pub fn transferred(&self) -> u32 {
        if self.status > 0 {
            self.status as u32
        } else {
            0
        }
    }

    pub fn is_in(&self) -> bool {
        self.dir == Dir::In
    }
}

enum Val {
    Str(String),
    Num(i64),
    Null,
}

/// Parse a single JSONL line into a [`Transfer`]. Errors are human-readable.
pub fn parse_jsonl_line(line: &str) -> Result<Transfer, String> {
    let b = line.as_bytes();
    let mut pos = 0usize;

    skip_ws(b, &mut pos);
    expect(b, &mut pos, b'{')?;
    skip_ws(b, &mut pos);

    let mut t: Option<u64> = None;
    let mut api: Option<String> = None;
    let mut dir: Option<Dir> = None;
    let mut ep: Option<u8> = None;
    let mut len: Option<u32> = None;
    let mut ret: Option<i32> = None;
    let mut status: Option<i32> = None;
    let mut hex: Option<String> = None;

    loop {
        skip_ws(b, &mut pos);
        if pos >= b.len() {
            return Err("unterminated object".into());
        }
        if b[pos] == b'}' {
            pos += 1;
            break;
        }
        if b[pos] == b',' {
            pos += 1;
            skip_ws(b, &mut pos);
        }

        let key = json_string(b, &mut pos)?;
        skip_ws(b, &mut pos);
        expect(b, &mut pos, b':')?;
        skip_ws(b, &mut pos);
        let value = json_value(b, &mut pos)?;

        match key.as_str() {
            "t" => t = Some(expect_num(&value, "t")? as u64),
            "api" => {
                api = match value {
                    Val::Null => None,
                    Val::Str(s) => Some(s),
                    Val::Num(_) => return Err("api must be a string or null".into()),
                }
            }
            "dir" => {
                let s = expect_str(&value, "dir")?;
                dir = Some(
                    Dir::from_str(s.as_str())
                        .ok_or_else(|| format!("bad dir value {s:?}"))?,
                );
            }
            "ep" => ep = Some(expect_num(&value, "ep")? as u8),
            "len" => len = Some(expect_num(&value, "len")? as u32),
            "ret" => ret = Some(expect_num(&value, "ret")? as i32),
            "status" => status = Some(expect_num(&value, "status")? as i32),
            "hex" => hex = Some(expect_str(&value, "hex")?),
            other => return Err(format!("unknown key {other:?}")),
        }
    }

    skip_ws(b, &mut pos);
    if pos != b.len() {
        return Err("trailing bytes after object".into());
    }

    Ok(Transfer {
        t: t.ok_or("missing t")?,
        api,
        dir: dir.ok_or("missing dir")?,
        ep: ep.ok_or("missing ep")?,
        len: len.ok_or("missing len")?,
        ret: ret.ok_or("missing ret")?,
        status: status.ok_or("missing status")?,
        hex: hex.unwrap_or_default(),
    })
}

/// Read a JSONL log file, skipping blank lines. Fails on the first bad line.
pub fn read_jsonl(path: &Path) -> Result<Vec<Transfer>, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    raw.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            parse_jsonl_line(l)
                .map_err(|e| format!("{}:{i}: {e}", path.display()))
        })
        .collect()
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && matches!(b[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

fn expect(b: &[u8], pos: &mut usize, c: u8) -> Result<(), String> {
    if b.get(*pos) == Some(&c) {
        *pos += 1;
        Ok(())
    } else {
        Err(format!("expected '{c}' at byte {}", *pos))
    }
}

fn json_value(b: &[u8], pos: &mut usize) -> Result<Val, String> {
    if *pos >= b.len() {
        return Err("unexpected end".into());
    }
    match b[*pos] {
        b'"' => Ok(Val::Str(json_string(b, pos)?)),
        b'n' => {
            if b.get(*pos..*pos + 4) == Some(b"null") {
                *pos += 4;
                Ok(Val::Null)
            } else {
                Err("bad null".into())
            }
        }
        b'-' | b'0'..=b'9' => Ok(Val::Num(json_number(b, pos)?)),
        other => Err(format!("unexpected byte {other:#x} in value")),
    }
}

/// Parse a quoted JSON string, handling the escapes the shim can produce.
fn json_string(b: &[u8], pos: &mut usize) -> Result<String, String> {
    expect(b, pos, b'"')?;
    let mut out = String::new();
    while *pos < b.len() {
        let c = b[*pos];
        match c {
            b'"' => {
                *pos += 1;
                return Ok(out);
            }
            b'\\' => {
                *pos += 1;
                if *pos >= b.len() {
                    return Err("bad escape".into());
                }
                let e = b[*pos];
                *pos += 1;
                match e {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'r' => out.push('\r'),
                    b'b' => out.push('\u{8}'),
                    b'f' => out.push('\u{c}'),
                    b'u' => {
                        let mut v: u32 = 0;
                        for _ in 0..4 {
                            let hex = b
                                .get(*pos)
                                .and_then(|ch| (ch.to_ascii_lowercase() as char).to_digit(16))
                                .ok_or("bad \\u escape")?;
                            v = v * 16 + hex;
                            *pos += 1;
                        }
                        match char::from_u32(v) {
                            Some(ch) => out.push(ch),
                            None => return Err("bad \\u code point".into()),
                        }
                    }
                    _ => return Err(format!("bad escape \\{e}")),
                }
            }
            // Raw byte. The shim only emits ASCII, so a byte-as-char copy is safe.
            _ => {
                out.push(c as char);
                *pos += 1;
            }
        }
    }
    Err("unterminated string".into())
}

fn json_number(b: &[u8], pos: &mut usize) -> Result<i64, String> {
    let start = *pos;
    if b.get(*pos) == Some(&b'-') {
        *pos += 1;
    }
    let mut seen = false;
    while *pos < b.len() && b[*pos].is_ascii_digit() {
        *pos += 1;
        seen = true;
    }
    if !seen {
        return Err("bad number".into());
    }
    let s = std::str::from_utf8(&b[start..*pos]).map_err(|_| "bad number")?;
    s.parse::<i64>().map_err(|_| "number out of range".into())
}

fn expect_str(v: &Val, field: &str) -> Result<String, String> {
    match v {
        Val::Str(s) => Ok(s.clone()),
        _ => Err(format!("{field} must be a string")),
    }
}

fn expect_num(v: &Val, field: &str) -> Result<i64, String> {
    match v {
        Val::Num(n) => Ok(*n),
        _ => Err(format!("{field} must be a number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_full_line() {
        let line = r#"{"t":123456789,"api":"Walabot_Trigger","dir":"in","ep":129,"len":4096,"ret":0,"status":4096,"hex":"000102ff"}"#;
        let tr = parse_jsonl_line(line).expect("parse");
        assert_eq!(tr.t, 123456789);
        assert_eq!(tr.api.as_deref(), Some("Walabot_Trigger"));
        assert_eq!(tr.dir, Dir::In);
        assert_eq!(tr.ep, 129);
        assert_eq!(tr.len, 4096);
        assert_eq!(tr.ret, 0);
        assert_eq!(tr.status, 4096);
        assert_eq!(tr.hex, "000102ff");
    }

    #[test]
    fn parses_null_api_and_out_dir() {
        let line = r#"{"t":1,"api":null,"dir":"out","ep":2,"len":64,"ret":0,"status":64,"hex":"aabb"}"#;
        let tr = parse_jsonl_line(line).expect("parse");
        assert_eq!(tr.api, None);
        assert_eq!(tr.dir, Dir::Out);
        assert_eq!(tr.transferred(), 64);
    }

    #[test]
    fn rejects_missing_dir() {
        let line = r#"{"t":1,"api":null,"ep":1,"len":1,"ret":0,"status":1,"hex":""}"#;
        assert!(parse_jsonl_line(line).is_err());
    }
}
