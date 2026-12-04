//! Projects and their points, saved as JSON files.

use crate::geo::CoordSystem;
use crate::gnss::Solution;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointKind {
    Survey,
    Input,
    Stakeout,
    Calculated,
}

impl PointKind {
    pub fn label(&self) -> &'static str {
        match self {
            PointKind::Survey => "Survey",
            PointKind::Input => "Input",
            PointKind::Stakeout => "Stakeout",
            PointKind::Calculated => "Calculated",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Point {
    pub name: String,
    pub code: String,
    pub n: f64,
    pub e: f64,
    pub z: f64,
    pub lat: f64,
    pub lon: f64,
    pub h: f64,
    pub antenna_height: f64,
    pub solution: Solution,
    pub hrms: f64,
    pub vrms: f64,
    pub pdop: f64,
    pub sats: u32,
    pub time: String,
    pub kind: PointKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub created: String,
    pub operator: String,
    pub remark: String,
    pub coord: CoordSystem,
    pub points: Vec<Point>,
    pub antenna_height: f64,
    pub next_index: u32,
    pub point_prefix: String,
    #[serde(default)]
    pub codes: Vec<String>,
    #[serde(default)]
    pub features: Vec<Feature>,
}

/// Points recorded in Polyline or Polygon mode, joined in recording order.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Feature {
    pub closed: bool,
    pub points: Vec<String>,
}

impl Project {
    pub fn new(name: &str, coord: CoordSystem) -> Self {
        Self {
            name: name.to_string(),
            created: now_string(),
            operator: String::new(),
            remark: String::new(),
            coord,
            points: Vec::new(),
            antenna_height: 1.8,
            next_index: 1,
            point_prefix: "PT".into(),
            codes: vec!["BM".into(), "TREE".into(), "ROAD".into(), "BLDG".into(), "FENCE".into(), "POLE".into()],
            features: Vec::new(),
        }
    }

    pub fn next_name(&self) -> String {
        format!("{}{}", self.point_prefix, self.next_index)
    }

    pub fn advance_name(&mut self, used: &str) {
        // keep the trailing number going, like the original's auto-increment of point names
        let digits: String = used.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
        if let Ok(n) = digits.parse::<u32>() {
            self.point_prefix = used[..used.len() - digits.len()].to_string();
            self.next_index = n + 1;
        } else {
            self.next_index += 1;
        }
    }

    pub fn find(&self, name: &str) -> Option<&Point> {
        self.points.iter().find(|p| p.name == name)
    }

    /// Re-derive every point's grid coordinates after the coordinate system changed.
    pub fn reproject(&mut self) {
        let cs = self.coord.clone();
        for p in &mut self.points {
            if p.kind == PointKind::Input || p.kind == PointKind::Calculated {
                let (lat, lon, h) = cs.to_geo(p.n, p.e, p.z);
                p.lat = lat;
                p.lon = lon;
                p.h = h;
            } else {
                let (n, e, z) = cs.to_grid(p.lat, p.lon, p.h);
                p.n = n;
                p.e = e;
                p.z = z;
            }
        }
    }

    pub fn csv(&self) -> String {
        let mut s = String::from("Name,Code,Northing,Easting,Elevation,Latitude,Longitude,Ellipsoid Height,Antenna Height,Solution,HRMS,VRMS,PDOP,Sats,Time\n");
        for p in &self.points {
            s.push_str(&format!(
                "{},{},{:.4},{:.4},{:.4},{:.9},{:.9},{:.4},{:.3},{},{:.3},{:.3},{:.2},{},{}\n",
                p.name, p.code, p.n, p.e, p.z, p.lat, p.lon, p.h, p.antenna_height,
                p.solution.label(), p.hrms, p.vrms, p.pdop, p.sats, p.time
            ));
        }
        s
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("eSurveyDesk")
}

pub fn projects_dir() -> PathBuf {
    data_dir().join("projects")
}

pub fn exports_dir() -> PathBuf {
    data_dir().join("exports")
}

fn safe_file_name(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect()
}

pub fn save_project(p: &Project) -> Result<PathBuf, String> {
    let dir = projects_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", safe_file_name(&p.name)));
    let text = serde_json::to_string_pretty(p).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn load_project(name: &str) -> Option<Project> {
    let path = projects_dir().join(format!("{}.json", safe_file_name(name)));
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn delete_project(name: &str) -> bool {
    let path = projects_dir().join(format!("{}.json", safe_file_name(name)));
    std::fs::remove_file(path).is_ok()
}

#[derive(Clone, Debug)]
pub struct ProjectEntry {
    pub name: String,
    pub created: String,
    pub points: usize,
}

pub fn list_projects() -> Vec<ProjectEntry> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(projects_dir()) {
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) == Some("json") {
                if let Ok(text) = std::fs::read_to_string(e.path()) {
                    if let Ok(p) = serde_json::from_str::<Project>(&text) {
                        out.push(ProjectEntry { name: p.name, created: p.created, points: p.points.len() });
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.created.cmp(&a.created));
    out
}

pub fn last_project_file() -> PathBuf {
    data_dir().join("last_project.txt")
}

pub fn now_string() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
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

pub fn today_name() -> String {
    let s = now_string();
    s[..10].replace('-', "")
}
