//! Drawing styles (.ssi files), as the original uses them: each string number (or range of
//! numbers, "10, 99, 10" = 10, 20 ... 90) has a style saying how its segments are drawn:
//! as lines, markers (points), polygons (filled areas), arrows, or text labels (D1, Z ...),
//! with a colour, line pattern and weight and marker symbol. DTM objects have their own
//! section (TRIOBJECTS) with face colours. The style file is named in the string file's
//! header; "SSI_STYLES:" means the program's own styles folder.

use eframe::egui::Color32;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pattern {
    Solid,
    Dotted,
    Dashed,
    DashDot,
    DashDotDot,
}

impl Pattern {
    /// Dash lengths in pixels: on, off, on, off ...
    pub fn dashes(&self) -> &'static [f32] {
        match self {
            Pattern::Solid => &[],
            Pattern::Dotted => &[1.5, 3.0],
            Pattern::Dashed => &[8.0, 5.0],
            Pattern::DashDot => &[9.0, 3.0, 1.5, 3.0],
            Pattern::DashDotDot => &[9.0, 3.0, 1.5, 3.0, 1.5, 3.0],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Marker {
    Plus,
    Cross,
    Star,
    Dot,
    Circle,
    FilledCircle,
    CircleDot,
    Triangle,
    TriangleDot,
    Square,
    FilledSquare,
    Diamond,
}

#[derive(Clone, PartialEq, Debug)]
pub enum LabelField {
    D(usize),
    X,
    Y,
    Z,
    StringSegment,
    StringNo,
}

#[derive(Clone, Debug)]
pub struct Style {
    pub label: String,
    pub method: String,
    pub line: bool,
    pub markers: bool,
    pub polygon: bool,
    pub arrow: bool,
    pub labels: Vec<LabelField>,
    pub color: Color32,
    pub face: Color32,
    /// faces are see-through (transmission other than black, or a hatch pattern)
    pub face_alpha: f32,
    pub pattern: Pattern,
    pub weight: f32,
    pub marker: Marker,
    pub marker_size: f32,
}

impl Style {
    pub fn line(color: Color32) -> Self {
        Style {
            label: String::new(),
            method: "line".into(),
            line: true,
            markers: false,
            polygon: false,
            arrow: false,
            labels: Vec::new(),
            color,
            face: color,
            face_alpha: 1.0,
            pattern: Pattern::Solid,
            weight: 1.0,
            marker: Marker::Plus,
            marker_size: 0.5,
        }
    }

    /// Marker size in pixels (sizes in the file are relative; 0.5 is the usual size).
    pub fn marker_px(&self) -> f32 {
        (3.0 + self.marker_size * 8.0).clamp(2.5, 12.0)
    }

    /// How the style draws, in plain words (for the legend).
    pub fn kind(&self) -> String {
        let mut k = Vec::new();
        if self.polygon {
            k.push("polygon");
        } else if self.arrow {
            k.push("arrow line");
        } else if self.line {
            k.push("line");
        }
        if self.markers {
            k.push("points");
        }
        if !self.labels.is_empty() {
            k.push("labels");
        }
        if k.is_empty() {
            k.push("line");
        }
        k.join(" + ")
    }
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub from: i64,
    pub to: i64,
    pub step: i64,
    pub style: Style,
}

impl Rule {
    fn matches(&self, n: i64) -> bool {
        if self.step == 0 || n < self.from.min(self.to) || n > self.from.max(self.to) {
            return n == self.from;
        }
        (n - self.from) % self.step == 0
    }
}

#[derive(Clone, Debug)]
pub struct StyleSet {
    pub name: String,
    pub path: Option<PathBuf>,
    pub default: Style,
    pub strings: Vec<Rule>,
    pub tri_default: Style,
    pub triobjects: Vec<Rule>,
}

impl StyleSet {
    pub fn for_string(&self, n: u32) -> &Style {
        self.strings.iter().find(|r| r.matches(n as i64)).map(|r| &r.style).unwrap_or(&self.default)
    }

    pub fn for_object(&self, n: u32) -> &Style {
        self.triobjects.iter().find(|r| r.matches(n as i64)).map(|r| &r.style).unwrap_or(&self.tri_default)
    }

    /// Read a styles file's text.
    pub fn parse(name: &str, text: &str) -> StyleSet {
        let mut set = StyleSet {
            name: name.to_string(),
            path: None,
            default: Style::line(Color32::YELLOW),
            strings: Vec::new(),
            tri_default: Style::line(Color32::from_rgb(140, 220, 140)),
            triobjects: Vec::new(),
        };
        let mut section = "";
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            if line.ends_with(':') && !line.contains('=') {
                section = if line.eq_ignore_ascii_case("STRINGS:") {
                    "s"
                } else if line.eq_ignore_ascii_case("TRIOBJECTS:") {
                    "t"
                } else {
                    "other"
                };
                continue;
            }
            let Some(eq) = line.find('=') else { continue };
            let key = line[..eq].trim();
            let style = parse_style(&line[eq + 1..]);
            match (section, key.eq_ignore_ascii_case("default")) {
                ("s", true) => set.default = style,
                ("t", true) => set.tri_default = style,
                ("s", false) | ("t", false) => {
                    if let Some((from, to, step)) = parse_key(key) {
                        let r = Rule { from, to, step, style };
                        if section == "s" {
                            set.strings.push(r);
                        } else {
                            set.triobjects.push(r);
                        }
                    }
                }
                _ => {}
            }
        }
        set
    }

    pub fn load(path: &Path) -> Option<StyleSet> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut s = StyleSet::parse(path.file_name().and_then(|n| n.to_str()).unwrap_or("styles.ssi"), &text);
        s.path = Some(path.to_path_buf());
        Some(s)
    }

    /// The built-in styles: the same values as the original's default styles.ssi
    /// (strings 1-9 and their tens 10-99, special numbers 30000-30008, DTM objects),
    /// used when no styles file can be found.
    pub fn builtin() -> StyleSet {
        let c = |r: f32, g: f32, b: f32| Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8);
        let digit = [
            c(1.0, 1.0, 1.0),
            c(1.0, 1.0, 1.0),
            c(0.0, 0.0, 1.0),
            c(0.0, 0.6, 0.8),
            c(0.478, 0.819, 0.478),
            c(0.349, 1.0, 0.349),
            c(1.0, 1.0, 0.0),
            c(1.0, 0.6, 0.2),
            c(1.0, 0.0, 0.0),
            c(1.0, 0.4, 1.0),
        ];
        let mut strings = Vec::new();
        for n in 1..=9 {
            strings.push(Rule { from: n, to: n, step: 0, style: Style::line(digit[n as usize]) });
        }
        for d in 0..=8 {
            strings.push(Rule { from: 10 + d, to: 99, step: 10, style: Style::line(digit[if d == 0 { 0 } else { d as usize + 1 }]) });
        }
        let special = [
            (30000, "thick grey arrow line", "arrow", parse_color("light grey").unwrap_or(Color32::LIGHT_GRAY), Pattern::Solid, 3.0),
            (30001, "dotted brown line", "line", c(0.698, 0.584, 0.29), Pattern::Dotted, 3.0),
            (30002, "polygon", "polygon", c(0.0, 1.0, 1.0), Pattern::Dashed, 1.0),
            (30003, "marker", "marker", c(0.803, 0.6, 0.596), Pattern::Solid, 1.0),
            (30005, "contour line", "line|z", c(0.98, 0.81, 0.69), Pattern::Solid, 1.0),
            (30006, "str&seg", "#string-segment-no", c(0.5, 1.0, 0.83), Pattern::Solid, 2.0),
            (30007, "d1 field", "d1", c(0.8, 0.0, 0.8), Pattern::Solid, 1.0),
            (30008, "z & triangle", "marker|z", c(0.709, 0.541, 0.521), Pattern::Solid, 1.0),
        ];
        for (n, label, method, col, pat, w) in special {
            let mut s = Style::line(col);
            s.label = label.into();
            apply_method(&mut s, method);
            s.pattern = pat;
            s.weight = w;
            if n == 30002 {
                s.face_alpha = 0.5;
            }
            if n == 30008 {
                s.marker = Marker::TriangleDot;
                s.marker_size = 0.35;
            }
            if n == 30003 || n == 30000 {
                s.marker = Marker::FilledCircle;
                s.marker_size = 0.2;
            }
            strings.push(Rule { from: n, to: n, step: 0, style: s });
        }
        let faces = [
            c(1.0, 0.84, 0.0),
            c(0.0, 0.0, 1.0),
            c(0.0, 0.6, 0.8),
            c(0.175, 0.8, 0.575),
            c(0.35, 1.0, 0.35),
            c(1.0, 1.0, 0.0),
            c(1.0, 0.6, 0.2),
            c(1.0, 0.0, 0.0),
            c(1.0, 0.4, 1.0),
        ];
        let mut triobjects = Vec::new();
        for (i, f) in faces.iter().enumerate() {
            let mut s = Style::line(Color32::BLUE);
            s.face = *f;
            triobjects.push(Rule { from: i as i64 + 1, to: i as i64 + 1, step: 0, style: s.clone() });
            let mut s2 = s;
            s2.face = *f;
            triobjects.push(Rule { from: 10 + i as i64, to: 20000, step: 10, style: s2 });
        }
        let mut tri_default = Style::line(Color32::BLUE);
        tri_default.face = c(0.56, 0.93, 0.56);
        StyleSet { name: "styles.ssi (built in)".into(), path: None, default: Style::line(Color32::YELLOW), strings, tri_default, triobjects }
    }
}

/// "7" -> (7, 7, 0); "10, 99, 10" -> (10, 99, 10); "1,5" -> (1, 5, 1).
fn parse_key(k: &str) -> Option<(i64, i64, i64)> {
    let nums: Vec<i64> = k.split(',').map(|s| s.trim().parse::<f64>().map(|v| v as i64)).collect::<Result<_, _>>().ok()?;
    match nums.as_slice() {
        [a] => Some((*a, *a, 0)),
        [a, b] => Some((*a, *b, 1)),
        [a, b, s] => Some((*a, *b, *s)),
        _ => None,
    }
}

/// Split on commas that are not inside brackets.
fn split_attrs(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if ch == ',' && depth <= 0 {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn apply_method(s: &mut Style, method: &str) {
    let m = method.trim().to_ascii_lowercase();
    s.method = m.clone();
    s.line = false;
    s.markers = false;
    s.polygon = false;
    s.arrow = false;
    s.labels.clear();
    for part in m.split('|') {
        let p = part.trim();
        // "z/200/5" style parameters after the field name are ignored
        let head = p.split('/').next().unwrap_or("").trim();
        match head {
            "line" => s.line = true,
            "marker" | "markers" | "point" | "points" => s.markers = true,
            "polygon" | "fill" => {
                s.polygon = true;
                s.line = true;
            }
            "arrow" | "arrows" => {
                s.arrow = true;
                s.line = true;
            }
            "z" => s.labels.push(LabelField::Z),
            "x" => s.labels.push(LabelField::X),
            "y" => s.labels.push(LabelField::Y),
            "#string-segment-no" | "#string-segment" => s.labels.push(LabelField::StringSegment),
            "#string-no" | "#string" => s.labels.push(LabelField::StringNo),
            d if d.starts_with('d') && d[1..].parse::<usize>().is_ok() => s.labels.push(LabelField::D(d[1..].parse().unwrap())),
            "" => {}
            _ => s.line = true,
        }
    }
    if !s.line && !s.markers && !s.polygon && s.labels.is_empty() {
        s.line = true;
    }
}

fn parse_style(attrs: &str) -> Style {
    let mut s = Style::line(Color32::YELLOW);
    let mut method_set = false;
    for a in split_attrs(attrs) {
        let Some(eq) = a.find('=') else { continue };
        let k = a[..eq].trim().to_ascii_lowercase();
        let v = a[eq + 1..].trim();
        match k.as_str() {
            "ssi_label" => s.label = v.to_string(),
            "ssi_method" => {
                apply_method(&mut s, v);
                method_set = true;
            }
            "hgs_color" => {
                let lv = v.to_ascii_lowercase();
                if lv.starts_with("faces=") {
                    // faces=(diffuse=..., specular=..., transmission=...)
                    let inner = v[6..].trim().trim_start_matches('(').trim_end_matches(')');
                    for part in split_attrs(inner) {
                        if let Some(e) = part.find('=') {
                            let pk = part[..e].trim().to_ascii_lowercase();
                            let pv = part[e + 1..].trim();
                            if pk == "diffuse" {
                                if let Some(col) = parse_color(pv) {
                                    s.face = col;
                                }
                            } else if pk == "transmission" {
                                if let Some(t) = parse_color(pv) {
                                    let lum = (t.r() as f32 + t.g() as f32 + t.b() as f32) / (3.0 * 255.0);
                                    s.face_alpha = (1.0 - lum * 0.8).clamp(0.15, 1.0);
                                }
                            }
                        }
                    }
                } else {
                    // lines=text=edges=markers=<colour>
                    let mut rest = v;
                    while let Some(e) = rest.find('=') {
                        let word = rest[..e].trim().to_ascii_lowercase();
                        if matches!(word.as_str(), "lines" | "text" | "edges" | "markers" | "polylines" | "polygons" | "line" | "marker") {
                            rest = &rest[e + 1..];
                        } else {
                            break;
                        }
                    }
                    if let Some(col) = parse_color(rest) {
                        s.color = col;
                    }
                }
            }
            "hgs_line_pattern" => s.pattern = parse_pattern(v),
            "hgs_line_weight" => s.weight = v.parse::<f32>().unwrap_or(1.0).clamp(0.5, 10.0),
            "hgs_marker_symbol" => s.marker = parse_marker(v),
            "hgs_marker_size" => s.marker_size = v.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0.5),
            "hgs_face_pattern" => {
                if !v.eq_ignore_ascii_case("solid") {
                    s.face_alpha = s.face_alpha.min(0.45);
                }
            }
            _ => {}
        }
    }
    if !method_set {
        s.line = true;
    }
    s
}

pub fn parse_pattern(v: &str) -> Pattern {
    let v = v.trim();
    let inner: String = if v.len() >= 2 { v.chars().skip(1).take(v.chars().count().saturating_sub(2)).collect() } else { v.to_string() };
    let i = inner.trim().to_ascii_lowercase();
    if i.contains("phantom") || i.contains("-..") {
        Pattern::DashDotDot
    } else if i.contains("-.") || i.contains("center") {
        Pattern::DashDot
    } else if i.contains("..") || i == "." {
        Pattern::Dotted
    } else if i.contains("- ") || i.contains("dash") {
        Pattern::Dashed
    } else if v.starts_with('[') && v.ends_with(']') {
        // [---] : the original's dashed-looking polygon edge
        Pattern::Dashed
    } else {
        Pattern::Solid
    }
}

pub fn parse_marker(v: &str) -> Marker {
    match v.trim() {
        "+" => Marker::Plus,
        "x" | "X" => Marker::Cross,
        "*" => Marker::Star,
        "." => Marker::Dot,
        "()" | "o" | "O" => Marker::Circle,
        "@" | "(*)" => Marker::FilledCircle,
        "(.)" | "(+)" | "(x)" => Marker::CircleDot,
        "/\\" => Marker::Triangle,
        "/.\\" | "/*\\" => Marker::TriangleDot,
        "[]" => Marker::Square,
        "[*]" | "[.]" | "[x]" => Marker::FilledSquare,
        "<>" | "<.>" | "<*>" => Marker::Diamond,
        _ => Marker::Plus,
    }
}

/// Colour names the style files use, and "r=.. g=.. b=..".
pub fn parse_color(v: &str) -> Option<Color32> {
    let v = v.trim().trim_matches(|c| c == '(' || c == ')').trim().to_ascii_lowercase();
    if v.is_empty() {
        return None;
    }
    if v.contains("r=") {
        let mut r = 0.0f32;
        let mut g = 0.0f32;
        let mut b = 0.0f32;
        for tok in v.split_whitespace() {
            if let Some(x) = tok.strip_prefix("r=") {
                r = x.parse().unwrap_or(0.0);
            } else if let Some(x) = tok.strip_prefix("g=") {
                g = x.parse().unwrap_or(0.0);
            } else if let Some(x) = tok.strip_prefix("b=") {
                b = x.parse().unwrap_or(0.0);
            }
        }
        let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        return Some(Color32::from_rgb(f(r), f(g), f(b)));
    }
    let base = |w: &str| -> Option<[f32; 3]> {
        Some(match w {
            "white" => [1.0, 1.0, 1.0],
            "black" => [0.0, 0.0, 0.0],
            "red" => [1.0, 0.0, 0.0],
            "green" => [0.0, 1.0, 0.0],
            "blue" => [0.0, 0.0, 1.0],
            "yellow" => [1.0, 1.0, 0.0],
            "cyan" => [0.0, 1.0, 1.0],
            "magenta" => [1.0, 0.0, 1.0],
            "fuchsia" => [1.0, 0.0, 1.0],
            "orange" => [1.0, 0.55, 0.0],
            "grey" | "gray" => [0.5, 0.5, 0.5],
            "silver" => [0.75, 0.75, 0.75],
            "brown" => [0.55, 0.3, 0.1],
            "peach" => [1.0, 0.8, 0.6],
            "apricot" => [0.98, 0.81, 0.69],
            "aquamarine" => [0.5, 1.0, 0.83],
            "gold" => [1.0, 0.84, 0.0],
            "pink" => [1.0, 0.75, 0.8],
            "purple" | "violet" => [0.5, 0.0, 0.5],
            "forest" => [0.13, 0.55, 0.13],
            "sienna" => [0.63, 0.32, 0.18],
            "burnt" => [0.8, 0.33, 0.0],
            "raw" => [0.82, 0.55, 0.35],
            "navy" => [0.0, 0.0, 0.5],
            "olive" => [0.5, 0.5, 0.0],
            "teal" => [0.0, 0.5, 0.5],
            "maroon" => [0.5, 0.0, 0.0],
            "lime" => [0.5, 1.0, 0.0],
            "tan" => [0.82, 0.71, 0.55],
            "beige" => [0.96, 0.96, 0.86],
            "ivory" => [1.0, 1.0, 0.94],
            "salmon" => [0.98, 0.5, 0.45],
            "coral" => [1.0, 0.5, 0.31],
            "khaki" => [0.94, 0.9, 0.55],
            "turquoise" => [0.25, 0.88, 0.82],
            _ => return None,
        })
    };
    let words: Vec<&str> = v.split_whitespace().collect();
    let mut acc = [0.0f32; 3];
    let mut n = 0.0;
    let mut light = 0;
    let mut dark = 0;
    for w in &words {
        match *w {
            "light" | "pale" => light += 1,
            "dark" | "deep" => dark += 1,
            "medium" | "ish" | "-ish" => {}
            _ => {
                if let Some(c) = base(w) {
                    for k in 0..3 {
                        acc[k] += c[k];
                    }
                    n += 1.0;
                }
            }
        }
    }
    // two-word names that are their own colour
    let joined = words.join(" ");
    if joined.contains("forest green") {
        acc = [0.13, 0.55, 0.13];
        n = 1.0;
    } else if joined.contains("burnt sienna") {
        acc = [0.91, 0.45, 0.32];
        n = 1.0;
    } else if joined.contains("raw sienna") {
        acc = [0.84, 0.54, 0.35];
        n = 1.0;
    }
    if n == 0.0 {
        return None;
    }
    let mut c = [acc[0] / n, acc[1] / n, acc[2] / n];
    for _ in 0..light {
        for k in 0..3 {
            c[k] = c[k] + (1.0 - c[k]) * 0.5;
        }
    }
    for _ in 0..dark {
        for k in 0..3 {
            c[k] *= 0.55;
        }
    }
    let f = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Color32::from_rgb(f(c[0]), f(c[1]), f(c[2])))
}

/// Folders where the program keeps its own styles ("SSI_STYLES:").
pub fn program_style_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(e) = std::env::var("SSI_STYLES") {
        v.push(PathBuf::from(e));
    }
    if let Ok(rd) = std::fs::read_dir("C:\\Users\\Public\\GEOVIA\\Surpac") {
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("share").join("styles")).filter(|p| p.is_dir()).collect();
        dirs.sort();
        v.extend(dirs);
    }
    v
}

/// Find the styles file a header names: "SSI_STYLES:x.ssi" in the program's styles folder,
/// a plain name beside the data file, in the working folder, or in the program's folder.
pub fn resolve(name: &str, data_dir: Option<&Path>, work_dir: &Path) -> Option<PathBuf> {
    let n = name.trim();
    if n.is_empty() {
        return None;
    }
    let (logical, file) = match n.find(':') {
        Some(i) if i > 1 => (Some(n[..i].to_ascii_uppercase()), n[i + 1..].trim().to_string()),
        _ => (None, n.to_string()),
    };
    let direct = Path::new(&file);
    if direct.is_absolute() && direct.is_file() {
        return Some(direct.to_path_buf());
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    if logical.is_none() {
        if let Some(d) = data_dir {
            dirs.push(d.to_path_buf());
        }
        dirs.push(work_dir.to_path_buf());
    } else if let Some(l) = &logical {
        if let Ok(e) = std::env::var(l) {
            dirs.push(PathBuf::from(e));
        }
    }
    dirs.extend(program_style_dirs());
    for d in dirs {
        let p = d.join(&file);
        if p.is_file() {
            return Some(p);
        }
        // names are not case sensitive on the original's platform
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().eq_ignore_ascii_case(&file) {
                    return Some(e.path());
                }
            }
        }
    }
    None
}
