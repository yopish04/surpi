//! Reading and writing string (.str) and DTM (.dtm) text files.
//! Format rules are in MECHANICS.md.

use crate::model::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[allow(dead_code)]
pub struct StrFile {
    pub header: StrHeader,
    pub axis: [P3; 2],
    pub segments: Vec<Segment>,
    /// Every record after the axis line in order, nulls as None (point number = index + 1).
    pub point_table: Vec<Option<P3>>,
    pub bad_lines: usize,
}

fn f(s: Option<&&str>) -> f64 {
    s.map(|v| v.trim().parse::<f64>().unwrap_or(0.0)).unwrap_or(0.0)
}

/// Builds segments from records in file order (text or binary).
pub struct StrBuilder {
    pub segments: Vec<Segment>,
    pub table: Vec<Option<P3>>,
    cur: Option<Segment>,
}

impl StrBuilder {
    pub fn new() -> Self {
        Self { segments: Vec::new(), table: Vec::new(), cur: None }
    }
    /// One record; returns false at the END record.
    pub fn record(&mut self, sn: i64, y: f64, x: f64, z: f64, desc: &str) -> bool {
        if sn == 0 {
            self.table.push(None);
            if let Some(s) = self.cur.take() {
                if !s.pts.is_empty() {
                    self.segments.push(s);
                }
            }
            let first = desc.split(',').next().unwrap_or("").trim();
            return !first.eq_ignore_ascii_case("END");
        }
        let sn = sn.unsigned_abs() as u32;
        let p = P3::new(x, y, z);
        self.table.push(Some(p));
        let pt = Point { p, desc: desc.to_string() };
        match self.cur.as_mut() {
            Some(s) if s.string == sn => s.pts.push(pt),
            _ => {
                if let Some(s) = self.cur.take() {
                    self.segments.push(s);
                }
                self.cur = Some(Segment { string: sn, pts: vec![pt] });
            }
        }
        true
    }
    pub fn finish(mut self) -> (Vec<Segment>, Vec<Option<P3>>) {
        if let Some(s) = self.cur.take() {
            if !s.pts.is_empty() {
                self.segments.push(s);
            }
        }
        (self.segments, self.table)
    }
}

pub fn parse_header(h: &str) -> StrHeader {
    let mut header = StrHeader::default();
    let parts: Vec<&str> = h.split(',').collect();
    header.location = parts.first().map(|s| s.trim().to_string()).unwrap_or_default();
    header.date = parts.get(1).map(|s| s.trim().to_string()).unwrap_or_default();
    // Real files are "location, date, purpose, styles" (e.g. "pit,28-Aug-01,,red_dtm.ssi");
    // the help's sample has an extra empty field. The styles file is the field naming a .ssi.
    let fields: Vec<String> = parts.iter().map(|s| s.trim().to_string()).collect();
    let si = fields.iter().rposition(|s| s.to_ascii_lowercase().ends_with(".ssi"));
    header.styles = si.map(|i| fields[i].clone()).unwrap_or_default();
    header.purpose = fields
        .iter()
        .enumerate()
        .skip(2)
        .filter(|(i, s)| Some(*i) != si && !s.is_empty())
        .map(|(_, s)| s.clone())
        .next()
        .unwrap_or_default();
    header
}

/// The axis line "0, y1, x1, z1, y2, x2, z2", if this is one.
pub fn parse_axis(a: &str) -> Option<[P3; 2]> {
    let parts: Vec<&str> = a.split(',').collect();
    if parts.first().map(|s| s.trim()) == Some("0") && parts.len() >= 4 {
        Some([P3::new(f(parts.get(2)), f(parts.get(1)), f(parts.get(3))), P3::new(f(parts.get(5)), f(parts.get(4)), f(parts.get(6)))])
    } else {
        None
    }
}

/// Fast number at the start of a field (falls back to the standard parser).
fn num(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0)
}

/// One text record into the builder; false at END (or a bare END line).
fn text_record(b: &mut StrBuilder, line: &str) -> Option<bool> {
    let mut it = line.splitn(5, ',');
    let first = it.next()?.trim();
    let sn = match first.parse::<i64>() {
        Ok(v) => v,
        Err(_) => {
            if first.eq_ignore_ascii_case("END") {
                return Some(false);
            }
            return None;
        }
    };
    let y = it.next().map(num).unwrap_or(0.0);
    let x = it.next().map(num).unwrap_or(0.0);
    let z = it.next().map(num).unwrap_or(0.0);
    let rest = it.next().unwrap_or("");
    // descriptions: trim each field and drop empty trailing ones
    let desc = if rest.trim().is_empty() {
        String::new()
    } else {
        let mut d: Vec<&str> = rest.split(',').map(|s| s.trim()).collect();
        while d.last().map(|s| s.is_empty()).unwrap_or(false) {
            d.pop();
        }
        d.join(",")
    };
    Some(b.record(sn, y, x, z, &desc))
}

pub fn parse_str(text: &str) -> StrFile {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().map(parse_header).unwrap_or_default();
    let mut axis = [P3::default(); 2];
    let mut b = StrBuilder::new();
    let mut bad = 0;
    if let Some(a) = lines.next() {
        match parse_axis(a) {
            Some(ax) => axis = ax,
            None => match text_record(&mut b, a) {
                Some(false) => {
                    let (segments, table) = b.finish();
                    return StrFile { header, axis, segments, point_table: table, bad_lines: 0 };
                }
                Some(true) => {}
                None => bad += 1,
            },
        }
    }
    for line in lines {
        match text_record(&mut b, line) {
            Some(true) => {}
            Some(false) => break,
            None => bad += 1,
        }
    }
    let (segments, table) = b.finish();
    StrFile { header, axis, segments, point_table: table, bad_lines: bad }
}

/// Read a string file, text or the original's binary form.
pub fn read_str_file(path: &Path) -> Result<StrFile, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if crate::binfmt::is_binary(&bytes) {
        crate::binfmt::parse_str(&bytes)
    } else {
        Ok(parse_str(&String::from_utf8_lossy(&bytes)))
    }
}
#[allow(dead_code)]
pub struct DtmFile {
    pub str_name: String,
    pub tris: Vec<[u32; 3]>,
    pub objects: usize,
    /// the first OBJECT number (its colour comes from the styles' TRIOBJECTS)
    pub first_object: u32,
}

pub fn parse_dtm(text: &str) -> DtmFile {
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    let str_name = header.split(',').next().unwrap_or("").trim().to_string();
    let mut tris = Vec::new();
    let mut objects = 0;
    let mut first_object = 0u32;
    let mut past_points = false;
    for line in lines {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let up = t.to_ascii_uppercase();
        if !past_points {
            if up.contains("END") {
                past_points = true;
            }
            continue;
        }
        if up.starts_with("OBJECT") {
            objects += 1;
            if first_object == 0 {
                first_object = t.split(',').nth(1).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(1);
            }
            continue;
        }
        if up.starts_with("TRISOLATION") {
            continue;
        }
        if up == "END" || up.starts_with("END") {
            // END closes a trisolation; more objects may follow.
            continue;
        }
        let nums: Vec<i64> = t.split(',').filter_map(|s| s.trim().parse::<i64>().ok()).collect();
        if nums.len() >= 4 && nums[1] > 0 && nums[2] > 0 && nums[3] > 0 {
            tris.push([nums[1] as u32, nums[2] as u32, nums[3] as u32]);
        }
    }
    DtmFile { str_name, tris, objects, first_object: first_object.max(1) }
}

pub fn load_layer(path: &Path) -> Result<Layer, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("layer").to_string();
    if ext == "dtm" {
        let bytes = std::fs::read(path).map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;
        // text or the original's binary form
        let d = if crate::binfmt::is_binary(&bytes) {
            crate::binfmt::parse_dtm(&bytes).map_err(|e| format!("{}: {}", path.display(), e))?
        } else {
            parse_dtm(&String::from_utf8_lossy(&bytes))
        };
        let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let mut str_path = dir.join(&d.str_name);
        if d.str_name.is_empty() || !str_path.exists() {
            str_path = path.with_extension("str");
        }
        let sf = read_str_file(&str_path).map_err(|e| format!("The DTM needs its string file {}: {}", str_path.display(), e))?;
        // Point numbers count every record (nulls included), starting at 1.
        // (a plain lookup table: fast for millions of triangles)
        let mut remap: Vec<u32> = vec![u32::MAX; sf.point_table.len()];
        let mut verts = Vec::new();
        let mut tris = Vec::with_capacity(d.tris.len());
        'outer: for t in &d.tris {
            let mut out = [0u32; 3];
            for k in 0..3 {
                let idx = (t[k] as usize).wrapping_sub(1);
                let p = match sf.point_table.get(idx) {
                    Some(Some(p)) => *p,
                    _ => continue 'outer,
                };
                if remap[idx] == u32::MAX {
                    verts.push(p);
                    remap[idx] = (verts.len() - 1) as u32;
                }
                out[k] = remap[idx];
            }
            tris.push(out);
        }
        let mut layer = Layer::new(&name);
        layer.header = sf.header;
        layer.axis = sf.axis;
        layer.segments = sf.segments;
        layer.dtm = Some(Dtm { verts, tris });
        layer.dtm_object = d.first_object;
        layer.path = Some(path.to_path_buf());
        Ok(layer)
    } else {
        let sf = read_str_file(path).map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;
        let mut layer = Layer::new(&name);
        layer.header = sf.header;
        layer.axis = sf.axis;
        layer.segments = sf.segments;
        layer.path = Some(path.to_path_buf());
        layer.show_faces = true;
        Ok(layer)
    }
}

fn days_to_civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Today's date in the header style of the original ("8-Feb-94").
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = days_to_civil(secs.div_euclid(86400));
    const MON: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{}-{}-{:02}", d, MON[(m - 1) as usize], y.rem_euclid(100))
}

fn key(p: &P3) -> (i64, i64, i64) {
    ((p.x * 1000.0).round() as i64, (p.y * 1000.0).round() as i64, (p.z * 1000.0).round() as i64)
}

/// Save a layer: always its .str file; with a DTM also the .dtm file beside it.
/// Returns the paths written.
pub fn save_layer(layer: &mut Layer, path: &Path) -> Result<Vec<PathBuf>, String> {
    let str_path = path.with_extension("str");
    let stem = str_path.file_stem().and_then(|s| s.to_str()).unwrap_or("data").to_string();
    let mut segs: Vec<Segment> = layer.segments.clone();

    // DTM vertices must exist as points of the string file; add any missing ones as spot heights.
    let mut extra: Vec<Point> = Vec::new();
    if let Some(d) = &layer.dtm {
        let mut have: std::collections::HashSet<(i64, i64, i64)> = std::collections::HashSet::new();
        for s in &segs {
            for p in &s.pts {
                have.insert(key(&p.p));
            }
        }
        let mut used = vec![false; d.verts.len()];
        for t in &d.tris {
            for &i in t {
                used[i as usize] = true;
            }
        }
        for (i, v) in d.verts.iter().enumerate() {
            if used[i] && have.insert(key(v)) {
                extra.push(Point { p: *v, desc: String::new() });
            }
        }
    }
    if !extra.is_empty() {
        let next = segs.iter().map(|s| s.string).max().unwrap_or(0) + 1;
        for p in extra {
            // spot heights: one point per segment so they are not joined by lines
            segs.push(Segment { string: next.min(32000), pts: vec![p] });
        }
    }
    // Strings are written in ascending string number, segments keep their order.
    let mut order: Vec<usize> = (0..segs.len()).collect();
    order.sort_by_key(|&i| segs[i].string);

    let mut out = String::new();
    let purpose = if layer.header.purpose.is_empty() { "Saved by Strata Studio".to_string() } else { layer.header.purpose.clone() };
    let styles = if layer.header.styles.is_empty() { "styles.ssi".to_string() } else { layer.header.styles.clone() };
    // location, date, purpose, styles - as the original writes it
    out.push_str(&format!("{},{},{},{}\n", stem, today(), purpose, styles));
    let a = layer.axis;
    out.push_str(&format!(
        "0, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}\n",
        a[0].y, a[0].x, a[0].z, a[1].y, a[1].x, a[1].z
    ));
    let mut numbers: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut n: u32 = 0;
    for &i in &order {
        let s = &segs[i];
        if s.pts.is_empty() {
            continue;
        }
        for p in &s.pts {
            n += 1;
            numbers.entry(key(&p.p)).or_insert(n);
            if p.desc.is_empty() {
                out.push_str(&format!("{}, {:.3}, {:.3}, {:.3},\n", s.string, p.p.y, p.p.x, p.p.z));
            } else {
                out.push_str(&format!("{}, {:.3}, {:.3}, {:.3}, {}\n", s.string, p.p.y, p.p.x, p.p.z, p.desc));
            }
        }
        n += 1;
        out.push_str("0, 0.000, 0.000, 0.000,\n");
    }
    out.push_str("0, 0.000, 0.000, 0.000, END\n");
    std::fs::write(&str_path, out).map_err(|e| format!("Cannot write {}: {}", str_path.display(), e))?;
    let mut written = vec![str_path.clone()];

    if let Some(d) = &layer.dtm {
        let dtm_path = str_path.with_extension("dtm");
        let mut o = String::new();
        let str_file = str_path.file_name().and_then(|s| s.to_str()).unwrap_or("data.str");
        // No checksum is written (allowed by the format; see MECHANICS.md).
        o.push_str(&format!("{}\n", str_file));
        o.push_str("0, 0.000, 0.000, 0.000, END\n");
        o.push_str("OBJECT, 1,\n");
        o.push_str("TRISOLATION, 1, neighbours=yes,validated=false,closed=no\n");
        let nb = neighbours(&d.tris);
        for (i, t) in d.tris.iter().enumerate() {
            let pn = |v: u32| numbers.get(&key(&d.verts[v as usize])).copied().unwrap_or(0);
            o.push_str(&format!(
                "{}, {}, {}, {}, {}, {}, {},\n",
                i + 1,
                pn(t[0]),
                pn(t[1]),
                pn(t[2]),
                nb[i][0],
                nb[i][1],
                nb[i][2]
            ));
        }
        o.push_str("END\n");
        std::fs::write(&dtm_path, o).map_err(|e| format!("Cannot write {}: {}", dtm_path.display(), e))?;
        written.push(dtm_path);
    }
    layer.modified = false;
    layer.path = Some(if layer.dtm.is_some() { str_path.with_extension("dtm") } else { str_path.clone() });
    layer.name = layer.path.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("layer").to_string();
    Ok(written)
}

/// Neighbour triangle numbers (1-based, 0 = none): n1 opposite vertex 3 (edge v1-v2),
/// n2 opposite vertex 1 (edge v2-v3), n3 opposite vertex 2 (edge v3-v1).
pub fn neighbours(tris: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    let ek = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
    for (i, t) in tris.iter().enumerate() {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            edges.entry(ek(a, b)).or_default().push(i);
        }
    }
    tris.iter()
        .enumerate()
        .map(|(i, t)| {
            let mut r = [0u32; 3];
            for (k, (a, b)) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].into_iter().enumerate() {
                if let Some(list) = edges.get(&ek(a, b)) {
                    if let Some(&o) = list.iter().find(|&&o| o != i) {
                        r[k] = o as u32 + 1;
                    }
                }
            }
            r
        })
        .collect()
}
