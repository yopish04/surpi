//! The original's binary string and DTM files (written with "binary=on"), worked out from
//! the demo data's binary files:
//! - String file: the header and axis lines as text, then 5 zero bytes, then records of
//!   [string i32][y f64][x f64][z f64][description, NUL-terminated], all numbers big-endian.
//!   String 0 ends a segment; a string-0 record whose description is "END" ends the file.
//! - DTM file: the header line as text, the same point records up to "END", then tagged
//!   records: 1 = OBJECT [number i32][text], 2 = TRISOLATION [number i32][text],
//!   3 = triangle [number][v1][v2][v3][n1][n2][n3] (i32 each) [text], -1 = end.

use crate::files::{parse_axis, parse_header, DtmFile, StrBuilder, StrFile};
use crate::model::P3;

/// Does this look like a binary file (NUL bytes near the start)?
pub fn is_binary(b: &[u8]) -> bool {
    b.iter().take(4096).any(|&c| c == 0)
}

#[inline]
fn i32_at(b: &[u8], o: usize) -> Option<i32> {
    b.get(o..o + 4).map(|s| i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

#[inline]
fn f64_at(b: &[u8], o: usize) -> Option<f64> {
    b.get(o..o + 8).map(|s| f64::from_be_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

/// The NUL-terminated text at `o` and the offset after it.
#[inline]
fn cstr_at(b: &[u8], o: usize) -> Option<(&str, usize)> {
    let rest = b.get(o..)?;
    let end = rest.iter().take(8192).position(|&c| c == 0)?;
    Some((std::str::from_utf8(&rest[..end]).unwrap_or(""), o + end + 1))
}

struct Rec<'a> {
    string: i32,
    y: f64,
    x: f64,
    z: f64,
    desc: &'a str,
}

#[inline]
fn rec_at(b: &[u8], o: usize) -> Option<(Rec<'_>, usize)> {
    let string = i32_at(b, o)?;
    let y = f64_at(b, o + 4)?;
    let x = f64_at(b, o + 12)?;
    let z = f64_at(b, o + 20)?;
    let (desc, next) = cstr_at(b, o + 28)?;
    Some((Rec { string, y, x, z, desc }, next))
}

fn plausible(r: &Rec) -> bool {
    let ok = |v: f64| v.is_finite() && v.abs() < 1e10 && (v == 0.0 || v.abs() > 1e-9);
    (0..=1_000_000).contains(&r.string) && ok(r.y) && ok(r.x) && ok(r.z) && r.desc.chars().all(|c| !c.is_control())
}

/// Where the point records start: normally 5 bytes after the text lines.
fn records_start(b: &[u8], after_text: usize) -> Option<usize> {
    let mut tries: Vec<usize> = vec![after_text + 5];
    tries.extend(after_text..after_text + 12);
    for s in tries {
        let mut o = s;
        let mut good = 0;
        for _ in 0..3 {
            match rec_at(b, o) {
                Some((r, n)) if plausible(&r) => {
                    good += 1;
                    o = n;
                    if r.string == 0 && r.desc.starts_with("END") {
                        break;
                    }
                }
                _ => break,
            }
        }
        if good >= 1 && (good == 3 || rec_at(b, s).map(|(r, _)| r.string == 0).unwrap_or(false)) {
            return Some(s);
        }
    }
    None
}

/// Feed the point records to a builder; returns the offset after the END record.
fn read_records(b: &[u8], start: usize, sb: &mut StrBuilder) -> usize {
    let mut o = start;
    while let Some((r, n)) = rec_at(b, o) {
        o = n;
        if !sb.record(r.string as i64, r.y, r.x, r.z, r.desc.trim()) {
            break;
        }
    }
    o
}

/// Skip the point records; returns the offset after the END record.
fn skip_records(b: &[u8], start: usize) -> usize {
    let mut o = start;
    while let Some((r, n)) = rec_at(b, o) {
        o = n;
        if r.string == 0 && r.desc.trim().starts_with("END") {
            break;
        }
    }
    o
}

fn after_lines(b: &[u8], n: usize) -> usize {
    let mut seen = 0;
    for (i, &c) in b.iter().enumerate() {
        if c == b'\n' {
            seen += 1;
            if seen == n {
                return i + 1;
            }
        }
    }
    b.len()
}

/// A binary string file.
pub fn parse_str(b: &[u8]) -> Result<StrFile, String> {
    let p1 = after_lines(b, 1);
    let p2 = after_lines(b, 2);
    let header = parse_header(String::from_utf8_lossy(&b[..p1]).trim_end());
    let axis = parse_axis(String::from_utf8_lossy(&b[p1..p2]).trim_end()).unwrap_or([P3::default(); 2]);
    let start = records_start(b, p2).ok_or("the binary string file's records could not be read")?;
    let mut sb = StrBuilder::new();
    read_records(b, start, &mut sb);
    let (segments, table) = sb.finish();
    Ok(StrFile { header, axis, segments, point_table: table, bad_lines: 0 })
}

/// A binary DTM file: its header's string file name, triangles and first object number.
pub fn parse_dtm(b: &[u8]) -> Result<DtmFile, String> {
    let p = after_lines(b, 1);
    let head = String::from_utf8_lossy(&b[..p]).to_string();
    let str_name = head.split(',').next().unwrap_or("").trim().to_string();
    let start = records_start(b, p).ok_or("the binary DTM file's points could not be read")?;
    let mut o = skip_records(b, start);
    let mut tris = Vec::with_capacity((b.len().saturating_sub(o)) / 33);
    let mut objects = 0;
    let mut first_object = 0u32;
    while let Some(tag) = i32_at(b, o) {
        o += 4;
        match tag {
            1 | 2 => {
                let id = i32_at(b, o).unwrap_or(1);
                o += 4;
                let Some((_, n)) = cstr_at(b, o) else { break };
                o = n;
                if tag == 1 {
                    objects += 1;
                    if first_object == 0 {
                        first_object = id.max(1) as u32;
                    }
                }
            }
            3 => {
                let v1 = i32_at(b, o + 4).unwrap_or(0);
                let v2 = i32_at(b, o + 8).unwrap_or(0);
                let v3 = i32_at(b, o + 12).unwrap_or(0);
                o += 28;
                let Some((_, n)) = cstr_at(b, o) else { break };
                o = n;
                if v1 > 0 && v2 > 0 && v3 > 0 {
                    tris.push([v1 as u32, v2 as u32, v3 as u32]);
                }
            }
            -1 => continue,
            _ => break,
        }
    }
    Ok(DtmFile { str_name, tris, objects, first_object: first_object.max(1) })
}
