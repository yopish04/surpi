//! Connection to the survey server (Supabase RPC functions), used by the drafter console.
//!
//! Requests go through Windows' own `curl.exe` (built into Windows 10/11), so the app needs no
//! TLS library. Each call runs on its own thread; results come back through `inbox` and are
//! applied on the next frame.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const DEFAULT_URL: &str = "https://dsfjtmyajhmeuexiykzm.supabase.co";
/// Public (anon) key: every function checks the drafter / rover token itself.
pub const DEFAULT_KEY: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6ImRzZmp0bXlhamhtZXVleGl5a3ptIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTU4MzI4NzQsImV4cCI6MjExMTQwODg3NH0.cRmi3J77v3XVetpUEaTMM843bmiTl_NUuNG-OB9k8Go";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cfg {
    pub url: String,
    pub key: String,
    pub token: String,
    #[serde(default)]
    pub job: String,
}

impl Default for Cfg {
    fn default() -> Self {
        Self { url: DEFAULT_URL.into(), key: DEFAULT_KEY.into(), token: String::new(), job: String::new() }
    }
}

fn cfg_path() -> std::path::PathBuf {
    crate::model::data_dir().join("server.json")
}

impl Cfg {
    pub fn load() -> Self {
        std::fs::read_to_string(cfg_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) {
        let p = cfg_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, t);
        }
    }
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Calls one server function. `params` must be a JSON object; the token is added here.
pub fn rpc(cfg: &Cfg, func: &str, params: Value) -> Result<Value, String> {
    let mut params = if params.is_object() { params } else { json!({}) };
    params["p_token"] = Value::String(cfg.token.trim().to_string());
    let body = serde_json::to_vec(&params).map_err(|e| e.to_string())?;
    let tmp = std::env::temp_dir().join(format!(
        "esd_rpc_{}_{}.json",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::write(&tmp, &body).map_err(|e| format!("Tidak bisa menulis file sementara: {e}"))?;
    let url = format!("{}/rest/v1/rpc/{}", cfg.url.trim().trim_end_matches('/'), func);
    let mut cmd = Command::new("curl");
    cmd.arg("-sS")
        .arg("-X")
        .arg("POST")
        .arg(&url)
        .arg("-H")
        .arg(format!("apikey: {}", cfg.key.trim()))
        .arg("-H")
        .arg(format!("Authorization: Bearer {}", cfg.key.trim()))
        .arg("-H")
        .arg("Content-Type: application/json")
        .arg("--data-binary")
        .arg(format!("@{}", tmp.display()))
        .arg("--max-time")
        .arg("120")
        .arg("-w")
        .arg("\\n%{http_code}");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let out = cmd.output();
    let _ = std::fs::remove_file(&tmp);
    let out = out.map_err(|e| format!("curl tidak bisa dijalankan: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Tidak bisa menghubungi server: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = match text.rfind('\n') {
        Some(i) => (text[..i].to_string(), text[i + 1..].trim().to_string()),
        None => (String::new(), text.trim().to_string()),
    };
    let code: u32 = code.parse().unwrap_or(0);
    let v: Value = if body.trim().is_empty() {
        Value::Null
    } else {
        match serde_json::from_str(&body) {
            Ok(v) => v,
            Err(e) => return Err(format!("Jawaban server tidak terbaca (HTTP {code}): {e}")),
        }
    };
    if code == 0 || code >= 400 {
        let msg = v
            .get("message")
            .and_then(|m| m.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("HTTP {code}"));
        return Err(msg);
    }
    Ok(v)
}

/// What a finished request was for.
#[derive(Clone, Debug)]
pub enum Tag {
    Whoami,
    Jobs,
    Accounts,
    Live,
    Points { job: String, incremental: bool },
    Design { job: String },
    Lines { job: String },
    Files { job: String },
    /// A change; afterwards refresh the job's lists and show the message.
    Done(String),
    AccountCreated(String),
    TokenReset(String),
    JobSaved,
    FileDownloaded(std::path::PathBuf),
    /// Downloaded and opened with the default program (point photos).
    FileOpen(std::path::PathBuf),
}

pub type Inbox = Arc<Mutex<Vec<(Tag, Result<Value, String>)>>>;

pub struct Srv {
    pub cfg: Cfg,
    pub me_name: String,
    pub me_role: String,
    pub status: String,
    pub inbox: Inbox,
    pub busy: usize,
    pub jobs: Vec<Value>,
    pub accounts: Vec<Value>,
    pub rovers: Vec<Value>,
    pub points: Vec<Value>,
    pub design: Vec<Value>,
    pub lines: Vec<Value>,
    pub files: Vec<Value>,
    pub last_point_at: Option<String>,
    pub live_inflight: bool,
    pub points_inflight: bool,
    pub last_live: f64,
    pub last_points: f64,
    pub view: usize,
    // forms
    pub new_account_name: String,
    pub new_account_role: usize,
    pub shown_token: Option<(String, String)>,
    pub job_edit_id: Option<String>,
    pub job_name: String,
    pub job_desc: String,
    pub job_cs_type: usize,
    pub job_tm3_zone: String,
    pub job_utm_zone: u32,
    pub job_utm_south: bool,
    pub job_cm: String,
    pub job_k: String,
    pub job_fe: String,
    pub job_fn: String,
    pub job_active: bool,
    pub design_path: String,
    pub design_replace: bool,
    pub line_name: String,
    pub line_points: String,
    pub file_path: String,
    pub filter_rover: String,
    pub map_zoom: f32,
    pub allow_delete: bool,
    /// Wall clock for polling (frame time slows down when the window is idle).
    pub clock: std::time::Instant,
    // job heights
    pub job_geoid_src: usize, // 0 built-in EGM96, 1 job file, 2 receiver MSL, 3 ellipsoid
    pub job_geoid_file_id: String,
    pub job_geoid_file_name: String,
    pub job_geoid_mode: usize, // 0 bilinear, 1 quadratic, 2 bicubic spline
    pub bm_rows: Vec<(String, String)>,
    pub job_vertical: Option<Value>,
    // horizontal local calibration: (point measured by a rover, local N, local E)
    pub cal_rows: Vec<(String, String, String)>,
    pub cal_fix_scale: bool,
    pub job_horizontal: Option<Value>,
    /// Code library of the job: (code, description, 0 point / 1 line / 2 polygon).
    pub code_rows: Vec<(String, String, usize)>,
}

impl Srv {
    pub fn new() -> Self {
        let cfg = Cfg::load();
        Self {
            cfg,
            me_name: String::new(),
            me_role: String::new(),
            status: "Belum terhubung".into(),
            inbox: Arc::new(Mutex::new(Vec::new())),
            busy: 0,
            jobs: Vec::new(),
            accounts: Vec::new(),
            rovers: Vec::new(),
            points: Vec::new(),
            design: Vec::new(),
            lines: Vec::new(),
            files: Vec::new(),
            last_point_at: None,
            live_inflight: false,
            points_inflight: false,
            last_live: -100.0,
            last_points: -100.0,
            view: 0,
            new_account_name: String::new(),
            new_account_role: 0,
            shown_token: None,
            job_edit_id: None,
            job_name: String::new(),
            job_desc: String::new(),
            job_cs_type: 0,
            job_tm3_zone: "48.2".into(),
            job_utm_zone: 48,
            job_utm_south: true,
            job_cm: "106.5".into(),
            job_k: "0.9999".into(),
            job_fe: "200000".into(),
            job_fn: "1500000".into(),
            job_active: true,
            design_path: String::new(),
            design_replace: false,
            line_name: String::new(),
            line_points: String::new(),
            file_path: String::new(),
            filter_rover: String::new(),
            map_zoom: 1.0,
            allow_delete: false,
            clock: std::time::Instant::now(),
            job_geoid_src: 0,
            job_geoid_file_id: String::new(),
            job_geoid_file_name: String::new(),
            job_geoid_mode: 2,
            bm_rows: vec![(String::new(), String::new())],
            job_vertical: None,
            cal_rows: vec![(String::new(), String::new(), String::new())],
            cal_fix_scale: false,
            job_horizontal: None,
            code_rows: Vec::new(),
        }
    }

    pub fn connected(&self) -> bool {
        self.me_role == "drafter"
    }

    pub fn call(&mut self, tag: Tag, func: &str, params: Value) {
        let cfg = self.cfg.clone();
        let inbox = self.inbox.clone();
        let func = func.to_string();
        self.busy += 1;
        std::thread::spawn(move || {
            let r = rpc(&cfg, &func, params);
            if let Ok(mut q) = inbox.lock() {
                q.push((tag, r));
            }
        });
    }

    /// Like `call`, but writes the downloaded file to `path`.
    pub fn download_file(&mut self, id: &str, path: std::path::PathBuf) {
        self.download(id, path, false);
    }

    /// Download a file and open it with the default program (photos).
    pub fn download_and_open(&mut self, id: &str, path: std::path::PathBuf) {
        self.download(id, path, true);
    }

    fn download(&mut self, id: &str, path: std::path::PathBuf, open: bool) {
        let cfg = self.cfg.clone();
        let inbox = self.inbox.clone();
        let id = id.to_string();
        self.busy += 1;
        std::thread::spawn(move || {
            let r = rpc(&cfg, "get_file", json!({ "p_id": id })).and_then(|v| {
                let b64 = v.get("content_b64").and_then(|s| s.as_str()).unwrap_or("");
                let bytes = b64_decode(b64).ok_or_else(|| "Isi file rusak".to_string())?;
                if let Some(d) = path.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
                Ok(Value::Null)
            });
            if let Ok(mut q) = inbox.lock() {
                q.push((if open { Tag::FileOpen(path) } else { Tag::FileDownloaded(path) }, r));
            }
        });
    }

    pub fn connect(&mut self) {
        self.cfg.save();
        self.me_role.clear();
        self.status = "Menghubungkan…".into();
        self.call(Tag::Whoami, "whoami", json!({}));
    }

    pub fn refresh_job(&mut self) {
        let job = self.cfg.job.clone();
        if job.is_empty() {
            return;
        }
        self.call(Tag::Design { job: job.clone() }, "list_design_points", json!({ "p_job": job }));
        self.call(Tag::Lines { job: job.clone() }, "list_design_lines", json!({ "p_job": job }));
        self.call(Tag::Files { job: job.clone() }, "list_files", json!({ "p_job": job }));
    }

    pub fn select_job(&mut self, id: &str) {
        self.cfg.job = id.to_string();
        self.cfg.save();
        self.points.clear();
        self.design.clear();
        self.lines.clear();
        self.files.clear();
        self.last_point_at = None;
        self.last_points = -100.0;
        self.last_live = -100.0;
        self.refresh_job();
    }

    pub fn job_name(&self) -> String {
        self.jobs
            .iter()
            .find(|j| j["id"].as_str() == Some(self.cfg.job.as_str()))
            .and_then(|j| j["name"].as_str())
            .unwrap_or("")
            .to_string()
    }

    /// Periodic polling and applying finished requests; call every frame.
    pub fn tick(&mut self, _frame_time: f64) -> Vec<String> {
        let time = self.clock.elapsed().as_secs_f64();
        let mut toasts = Vec::new();
        let done: Vec<(Tag, Result<Value, String>)> = match self.inbox.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => Vec::new(),
        };
        for (tag, res) in done {
            self.busy = self.busy.saturating_sub(1);
            match (tag, res) {
                (Tag::Whoami, Ok(v)) => {
                    let role = v["role"].as_str().unwrap_or("").to_string();
                    self.me_name = v["name"].as_str().unwrap_or("").to_string();
                    if role == "drafter" {
                        self.me_role = role;
                        self.status = format!("Terhubung sebagai {}", self.me_name);
                        self.call(Tag::Jobs, "list_jobs", json!({}));
                        self.call(Tag::Accounts, "admin_list_accounts", json!({}));
                        self.refresh_job();
                    } else {
                        self.me_role.clear();
                        self.status = "Token ini bukan akun drafter".into();
                    }
                }
                (Tag::Whoami, Err(e)) => {
                    self.me_role.clear();
                    self.status = format!("Gagal masuk: {e}");
                }
                (Tag::Jobs, Ok(v)) => {
                    self.jobs = v.as_array().cloned().unwrap_or_default();
                    if self.cfg.job.is_empty() || !self.jobs.iter().any(|j| j["id"].as_str() == Some(self.cfg.job.as_str())) {
                        if let Some(id) = self.jobs.first().and_then(|j| j["id"].as_str()).map(|s| s.to_string()) {
                            self.select_job(&id);
                        }
                    }
                }
                (Tag::Accounts, Ok(v)) => self.accounts = v.as_array().cloned().unwrap_or_default(),
                (Tag::Live, r) => {
                    self.live_inflight = false;
                    match r {
                        Ok(v) => self.rovers = v.as_array().cloned().unwrap_or_default(),
                        Err(e) => self.status = format!("Server: {e}"),
                    }
                }
                (Tag::Points { job, incremental }, r) => {
                    self.points_inflight = false;
                    if let Ok(v) = r {
                        if job == self.cfg.job {
                            let arr = v.as_array().cloned().unwrap_or_default();
                            if !incremental {
                                self.points.clear();
                            }
                            for p in arr {
                                if let Some(t) = p["created_at"].as_str() {
                                    self.last_point_at = Some(t.to_string());
                                }
                                self.points.push(p);
                            }
                        }
                    }
                }
                (Tag::Design { job }, Ok(v)) if job == self.cfg.job => self.design = v.as_array().cloned().unwrap_or_default(),
                (Tag::Lines { job }, Ok(v)) if job == self.cfg.job => self.lines = v.as_array().cloned().unwrap_or_default(),
                (Tag::Files { job }, Ok(v)) if job == self.cfg.job => self.files = v.as_array().cloned().unwrap_or_default(),
                (Tag::Done(msg), Ok(_)) => {
                    toasts.push(msg);
                    self.refresh_job();
                    self.call(Tag::Jobs, "list_jobs", json!({}));
                    self.call(Tag::Accounts, "admin_list_accounts", json!({}));
                }
                (Tag::AccountCreated(name), Ok(v)) => {
                    let token = v["token"].as_str().unwrap_or("").to_string();
                    self.shown_token = Some((name, token));
                    self.call(Tag::Accounts, "admin_list_accounts", json!({}));
                }
                (Tag::TokenReset(name), Ok(v)) => {
                    self.shown_token = Some((name, v.as_str().unwrap_or("").to_string()));
                }
                (Tag::JobSaved, Ok(v)) => {
                    toasts.push("Pekerjaan disimpan".into());
                    if let Some(id) = v.as_str() {
                        let id = id.to_string();
                        self.select_job(&id);
                    }
                    self.job_edit_id = None;
                    self.call(Tag::Jobs, "list_jobs", json!({}));
                }
                (Tag::FileDownloaded(p), Ok(_)) => toasts.push(format!("Tersimpan: {}", p.display())),
                (Tag::FileOpen(p), Ok(_)) => {
                    let opened = if cfg!(windows) {
                        std::process::Command::new("explorer").arg(&p).spawn().is_ok()
                    } else {
                        std::process::Command::new("xdg-open").arg(&p).spawn().is_ok()
                    };
                    toasts.push(if opened { format!("Foto dibuka: {}", p.display()) } else { format!("Tersimpan: {}", p.display()) });
                }
                (_, Err(e)) => toasts.push(format!("Gagal: {e}")),
                _ => {}
            }
        }
        if self.connected() && !self.cfg.job.is_empty() {
            if !self.live_inflight && time - self.last_live > 3.0 {
                self.live_inflight = true;
                self.last_live = time;
                let job = self.cfg.job.clone();
                self.call(Tag::Live, "list_rover_status", json!({ "p_job": job }));
            }
            if !self.points_inflight && time - self.last_points > 10.0 {
                self.points_inflight = true;
                self.last_points = time;
                let job = self.cfg.job.clone();
                let since = self.last_point_at.clone();
                let incremental = since.is_some();
                self.call(
                    Tag::Points { job: job.clone(), incremental },
                    "list_points",
                    json!({ "p_job": job, "p_since": since }),
                );
            }
        }
        toasts
    }
}

// ---------- base64 (no extra crate) ----------

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { B64[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut val = [255u8; 256];
    for (i, c) in B64.iter().enumerate() {
        val[*c as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        if c == b'\n' || c == b'\r' || c == b' ' {
            continue;
        }
        let v = val[c as usize];
        if v == 255 {
            return None;
        }
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Grid coordinate system of a job from its stored JSON.
pub fn job_coord_system(coord: &Value) -> Option<crate::geo::CoordSystem> {
    use crate::geo::{CoordSystem, Ellipsoid, ProjKind, Projection};
    let wgs = Ellipsoid::new("WGS84", 6378137.0, 298.257223563);
    let (name, cm, k, fe, fnorth) = match coord["type"].as_str()? {
        "tm3" => {
            let zone = coord["zone"].as_str()?;
            let mut it = zone.split('.');
            let z: i32 = it.next()?.parse().ok()?;
            let half: i32 = it.next()?.parse().ok()?;
            let utm_cm = z as f64 * 6.0 - 183.0;
            (format!("TM-3 {zone}"), utm_cm + if half == 1 { -1.5 } else { 1.5 }, 0.9999, 200000.0, 1500000.0)
        }
        "utm" => {
            let z = coord["zone"].as_i64()?;
            let south = coord["south"].as_bool().unwrap_or(true);
            (format!("UTM {}{}", z, if south { "S" } else { "N" }), z as f64 * 6.0 - 183.0, 0.9996, 500000.0, if south { 10_000_000.0 } else { 0.0 })
        }
        "custom" => (
            coord["name"].as_str().unwrap_or("Custom TM").to_string(),
            coord["cm"].as_f64()?,
            coord["k"].as_f64().unwrap_or(1.0),
            coord["fe"].as_f64().unwrap_or(500000.0),
            coord["fn"].as_f64().unwrap_or(0.0),
        ),
        _ => return None,
    };
    Some(CoordSystem {
        name,
        source: wgs.clone(),
        target: wgs,
        proj: Projection {
            kind: ProjKind::GaussKruger,
            central_meridian: cm,
            false_northing: fnorth,
            false_easting: fe,
            scale: k,
            origin_lat: 0.0,
            proj_height: 0.0,
        },
        four: None,
        dh: 0.0,
    })
}

/// Height calibration on benchmarks, the same rule as the rover app:
/// H_local = H_geoid + dh + north_ppm·1e-6·(N − n0) + east_ppm·1e-6·(E − e0).
/// One or two benchmarks give a constant shift; three or more also fit the slopes.
#[derive(Clone, Debug)]
pub struct VFit {
    pub dh: f64,
    pub north_ppm: f64,
    pub east_ppm: f64,
    pub n0: f64,
    pub e0: f64,
    pub residuals: Vec<f64>,
    pub rms: f64,
}

impl VFit {
    pub fn correction(&self, n: f64, e: f64) -> f64 {
        self.dh + self.north_ppm * 1e-6 * (n - self.n0) + self.east_ppm * 1e-6 * (e - self.e0)
    }
}

pub fn vertical_fit(n: &[f64], e: &[f64], h_meas: &[f64], h_known: &[f64]) -> Option<VFit> {
    let k = n.len();
    if k == 0 || e.len() != k || h_meas.len() != k || h_known.len() != k {
        return None;
    }
    let kf = k as f64;
    let n0 = n.iter().sum::<f64>() / kf;
    let e0 = e.iter().sum::<f64>() / kf;
    let dh = (0..k).map(|i| h_known[i] - h_meas[i]).sum::<f64>() / kf;
    let (mut north_ppm, mut east_ppm) = (0.0, 0.0);
    if k >= 3 {
        let (mut sxx, mut syy, mut sxy, mut sxd, mut syd) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for i in 0..k {
            let (x, y, d) = (n[i] - n0, e[i] - e0, h_known[i] - h_meas[i] - dh);
            sxx += x * x;
            syy += y * y;
            sxy += x * y;
            sxd += x * d;
            syd += y * d;
        }
        let det = sxx * syy - sxy * sxy;
        if det.abs() > 1e-9 * (sxx * syy).max(1.0) {
            north_ppm = (sxd * syy - syd * sxy) / det * 1e6;
            east_ppm = (syd * sxx - sxd * sxy) / det * 1e6;
        }
    }
    let mut f = VFit { dh, north_ppm, east_ppm, n0, e0, residuals: Vec::new(), rms: 0.0 };
    let res: Vec<f64> = (0..k).map(|i| h_known[i] - (h_meas[i] + f.correction(n[i], e[i]))).collect();
    f.rms = (res.iter().map(|r| r * r).sum::<f64>() / kf).sqrt();
    f.residuals = res;
    Some(f)
}

/// Horizontal local calibration, the same rule as the rover app (2D similarity, 4 parameters):
/// N = N0 + a·(n − n0) − b·(e − e0),  E = E0 + b·(n − n0) + a·(e − e0),  a = s·cos θ, b = s·sin θ.
/// One control point gives a shift only; two or more also rotation and scale (least squares).
#[derive(Clone, Debug)]
pub struct HFit {
    pub n0: f64,
    pub e0: f64,
    pub big_n0: f64,
    pub big_e0: f64,
    pub a: f64,
    pub b: f64,
    pub res_n: Vec<f64>,
    pub res_e: Vec<f64>,
    pub rms: f64,
}

impl HFit {
    pub fn apply(&self, n: f64, e: f64) -> (f64, f64) {
        let (dn, de) = (n - self.n0, e - self.e0);
        (self.big_n0 + self.a * dn - self.b * de, self.big_e0 + self.b * dn + self.a * de)
    }
    pub fn scale_ppm(&self) -> f64 {
        (self.a.hypot(self.b) - 1.0) * 1e6
    }
    pub fn rot_deg(&self) -> f64 {
        self.b.atan2(self.a).to_degrees()
    }
}

pub fn helmert_fit(n: &[f64], e: &[f64], big_n: &[f64], big_e: &[f64], fix_scale: bool) -> Option<HFit> {
    let k = n.len();
    if k == 0 || e.len() != k || big_n.len() != k || big_e.len() != k {
        return None;
    }
    let kf = k as f64;
    let mean = |v: &[f64]| v.iter().sum::<f64>() / kf;
    let mut f = HFit { n0: mean(n), e0: mean(e), big_n0: mean(big_n), big_e0: mean(big_e), a: 1.0, b: 0.0, res_n: vec![], res_e: vec![], rms: 0.0 };
    if k >= 2 {
        let (mut sxx, mut sa, mut sb) = (0.0, 0.0, 0.0);
        for i in 0..k {
            let (dn, de, d_n, d_e) = (n[i] - f.n0, e[i] - f.e0, big_n[i] - f.big_n0, big_e[i] - f.big_e0);
            sxx += dn * dn + de * de;
            sa += dn * d_n + de * d_e;
            sb += dn * d_e - de * d_n;
        }
        if sxx > 1e-6 {
            if fix_scale {
                let t = sb.atan2(sa);
                f.a = t.cos();
                f.b = t.sin();
            } else {
                f.a = sa / sxx;
                f.b = sb / sxx;
            }
        }
    }
    let mut ss = 0.0;
    for i in 0..k {
        let (qn, qe) = f.apply(n[i], e[i]);
        f.res_n.push(big_n[i] - qn);
        f.res_e.push(big_e[i] - qe);
        ss += (big_n[i] - qn).powi(2) + (big_e[i] - qe).powi(2);
    }
    f.rms = (ss / kf).sqrt();
    Some(f)
}

/// Length of a polyline [(n, e)]; closed adds the closing side.
pub fn poly_length(v: &[(f64, f64)], closed: bool) -> f64 {
    let mut s: f64 = v.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    if closed && v.len() > 2 {
        s += (v[0].0 - v[v.len() - 1].0).hypot(v[0].1 - v[v.len() - 1].1);
    }
    s
}

/// Area of a polygon [(n, e)], m².
pub fn poly_area(v: &[(f64, f64)]) -> f64 {
    if v.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..v.len() {
        let (p, q) = (v[i], v[(i + 1) % v.len()]);
        s += p.1 * q.0 - q.1 * p.0;
    }
    s.abs() / 2.0
}

/// GNSS grid coordinates of a measured point before any local calibration.
pub fn raw_ne(p: &Value) -> (f64, f64) {
    let n = p["n_raw"].as_f64().or(p["n"].as_f64()).unwrap_or(f64::NAN);
    let e = p["e_raw"].as_f64().or(p["e"].as_f64()).unwrap_or(f64::NAN);
    (n, e)
}

/// Lines and polygons measured by the rovers: (rover, name, "line"|"polygon", vertices) in recording order.
pub fn features(points: &[Value]) -> Vec<(String, String, String, Vec<(f64, f64)>)> {
    let mut out: Vec<(String, String, String, Vec<(f64, f64)>)> = Vec::new();
    for p in points {
        let g = p["geom"].as_str().unwrap_or("point");
        if g != "line" && g != "polygon" {
            continue;
        }
        let (rover, name) = (p["rover"].as_str().unwrap_or("").to_string(), p["feature"].as_str().unwrap_or("").to_string());
        let (Some(n), Some(e)) = (p["n"].as_f64(), p["e"].as_f64()) else { continue };
        match out.iter_mut().find(|f| f.0 == rover && f.1 == name && f.2 == g) {
            Some(f) => f.3.push((n, e)),
            None => out.push((rover, name, g.to_string(), vec![(n, e)])),
        }
    }
    out
}

fn dxf_layer(s: &str) -> String {
    let l: String = s.trim().chars().map(|c| if "<>/\\\":;?*|=,` ".contains(c) { '_' } else { c }).take(60).collect();
    if l.is_empty() { "TITIK".into() } else { l }
}

/// Measured points (layer = code), lines and polygons as DXF R12 (same layout as the rover app's export).
pub fn export_dxf(points: &[Value]) -> String {
    let mut ent = String::new();
    let mut layers: Vec<String> = Vec::new();
    let g = |b: &mut String, code: i32, v: &str| {
        b.push_str(&format!("{code}\r\n{v}\r\n"));
    };
    let f = |v: f64| format!("{:.4}", if v.is_finite() { v } else { 0.0 });
    let num = |p: &Value, k: &str| p[k].as_f64().unwrap_or(f64::NAN);
    for p in points {
        let code = p["code"].as_str().unwrap_or("");
        let layer = dxf_layer(if code.is_empty() { if p["kind"].as_str() == Some("stakeout") { "STAKEOUT" } else { "TITIK" } } else { code });
        if !layers.contains(&layer) {
            layers.push(layer.clone());
        }
        let (n, e, z) = (num(p, "n"), num(p, "e"), num(p, "z"));
        if !n.is_finite() || !e.is_finite() {
            continue;
        }
        g(&mut ent, 0, "POINT");
        g(&mut ent, 8, &layer);
        g(&mut ent, 10, &f(e));
        g(&mut ent, 20, &f(n));
        g(&mut ent, 30, &f(z));
        g(&mut ent, 0, "TEXT");
        g(&mut ent, 8, &layer);
        g(&mut ent, 10, &f(e + 0.12));
        g(&mut ent, 20, &f(n + 0.06));
        g(&mut ent, 30, &f(z));
        g(&mut ent, 40, "0.3");
        g(&mut ent, 1, p["name"].as_str().unwrap_or(""));
    }
    for (rover, name, geom, _) in features(points) {
        let layer = dxf_layer(&format!("{}_{}", if geom == "polygon" { "POLIGON" } else { "GARIS" }, name));
        if !layers.contains(&layer) {
            layers.push(layer.clone());
        }
        let verts: Vec<&Value> = points
            .iter()
            .filter(|p| p["geom"].as_str() == Some(geom.as_str()) && p["feature"].as_str().unwrap_or("") == name && p["rover"].as_str().unwrap_or("") == rover)
            .collect();
        if verts.len() < 2 {
            continue;
        }
        g(&mut ent, 0, "POLYLINE");
        g(&mut ent, 8, &layer);
        g(&mut ent, 66, "1");
        g(&mut ent, 10, "0");
        g(&mut ent, 20, "0");
        g(&mut ent, 30, "0");
        g(&mut ent, 70, &((if geom == "polygon" { 1 } else { 0 }) | 8).to_string());
        for v in verts {
            g(&mut ent, 0, "VERTEX");
            g(&mut ent, 8, &layer);
            g(&mut ent, 10, &f(num(v, "e")));
            g(&mut ent, 20, &f(num(v, "n")));
            g(&mut ent, 30, &f(num(v, "z")));
            g(&mut ent, 70, "32");
        }
        g(&mut ent, 0, "SEQEND");
        g(&mut ent, 8, &layer);
    }
    let mut out = String::new();
    for (c, v) in [(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009"), (0, "ENDSEC"), (0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LAYER")] {
        g(&mut out, c, v);
    }
    g(&mut out, 70, &(layers.len() + 1).to_string());
    for (i, l) in layers.iter().enumerate() {
        g(&mut out, 0, "LAYER");
        g(&mut out, 2, l);
        g(&mut out, 70, "0");
        g(&mut out, 62, &(i % 6 + 1).to_string());
        g(&mut out, 6, "CONTINUOUS");
    }
    for (c, v) in [(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")] {
        g(&mut out, c, v);
    }
    out.push_str(&ent);
    g(&mut out, 0, "ENDSEC");
    g(&mut out, 0, "EOF");
    out
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Measured points, lines and polygons as KML (WGS84) for Google Earth.
pub fn export_kml(points: &[Value], title: &str) -> String {
    let num = |p: &Value, k: &str| p[k].as_f64().unwrap_or(f64::NAN);
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\"><Document>\n");
    out.push_str(&format!("<name>{}</name>\n", xml(title)));
    out.push_str("<Style id=\"g\"><LineStyle><color>ffee6e43</color><width>3</width></LineStyle><PolyStyle><color>40ee6e43</color></PolyStyle></Style>\n<Folder><name>Titik</name>\n");
    let mut feats: Vec<(String, String, String, Vec<String>)> = Vec::new();
    for p in points {
        let (lat, lon) = (num(p, "lat"), num(p, "lon"));
        if !lat.is_finite() || !lon.is_finite() {
            continue;
        }
        let c = format!("{:.9},{:.9},{:.3}", lon, lat, if num(p, "h").is_finite() { num(p, "h") } else { 0.0 });
        out.push_str(&format!(
            "<Placemark><name>{}</name><description>{}</description><Point><coordinates>{}</coordinates></Point></Placemark>\n",
            xml(p["name"].as_str().unwrap_or("")),
            xml(&format!("{} · {} · N {:.3} E {:.3} Z {:.3}", p["rover"].as_str().unwrap_or(""), p["code"].as_str().unwrap_or(""), num(p, "n"), num(p, "e"), num(p, "z"))),
            c
        ));
        let geom = p["geom"].as_str().unwrap_or("point");
        if geom == "line" || geom == "polygon" {
            let (rover, name) = (p["rover"].as_str().unwrap_or("").to_string(), p["feature"].as_str().unwrap_or("").to_string());
            match feats.iter_mut().find(|f| f.0 == rover && f.1 == name && f.2 == geom) {
                Some(f) => f.3.push(c),
                None => feats.push((rover, name, geom.to_string(), vec![c])),
            }
        }
    }
    out.push_str("</Folder>\n<Folder><name>Garis dan poligon</name>\n");
    for (rover, name, geom, cs) in feats {
        out.push_str(&format!("<Placemark><name>{} ({})</name><styleUrl>#g</styleUrl>", xml(&name), xml(&rover)));
        if geom == "polygon" {
            out.push_str(&format!("<Polygon><outerBoundaryIs><LinearRing><coordinates>{} {}</coordinates></LinearRing></outerBoundaryIs></Polygon>", cs.join(" "), cs[0]));
        } else {
            out.push_str(&format!("<LineString><coordinates>{}</coordinates></LineString>", cs.join(" ")));
        }
        out.push_str("</Placemark>\n");
    }
    out.push_str("</Folder></Document></kml>\n");
    out
}

/// GGA quality code (as stored by the rovers) to a label.
pub fn solution_label(q: i64) -> &'static str {
    match q {
        4 => "Fixed",
        5 => "Float",
        2 => "DGPS",
        1 => "Single",
        3 => "PPS",
        6 => "DR",
        _ => "-",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vertical_fit_plane() {
        let n = [1000.0, 1500.0, 1200.0, 900.0];
        let e = [2000.0, 2100.0, 2600.0, 2400.0];
        let hm = [10.0, 12.0, 11.0, 9.5];
        let hk: Vec<f64> = (0..4).map(|i| hm[i] + 0.35 + 20e-6 * (n[i] - 1150.0) - 10e-6 * (e[i] - 2275.0)).collect();
        let f = vertical_fit(&n, &e, &hm, &hk).unwrap();
        assert!((f.north_ppm - 20.0).abs() < 1e-6 && (f.east_ppm + 10.0).abs() < 1e-6 && f.rms < 1e-9);
    }
    #[test]
    fn helmert_four_parameters() {
        let (s, t) = (1.000085_f64, 0.35_f64.to_radians());
        let gn = [9301000.0, 9301250.0, 9300800.0, 9301100.0];
        let ge = [701000.0, 701300.0, 701150.0, 700700.0];
        let (mut ln, mut le) = (vec![], vec![]);
        for i in 0..4 {
            let (dn, de) = (gn[i] - 9301000.0, ge[i] - 701000.0);
            ln.push(5000.0 + s * (t.cos() * dn - t.sin() * de));
            le.push(3000.0 + s * (t.sin() * dn + t.cos() * de));
        }
        let f = helmert_fit(&gn, &ge, &ln, &le, false).unwrap();
        assert!((f.scale_ppm() - 85.0).abs() < 1e-3 && (f.rot_deg() - 0.35).abs() < 1e-7 && f.rms < 1e-6);
        let one = helmert_fit(&[100.0], &[200.0], &[110.5], &[190.25], false).unwrap();
        let (a, b) = one.apply(150.0, 260.0);
        assert!((a - 160.5).abs() < 1e-9 && (b - 250.25).abs() < 1e-9);
        let sq = [(0.0, 0.0), (0.0, 10.0), (20.0, 10.0), (20.0, 0.0)];
        assert!((poly_area(&sq) - 200.0).abs() < 1e-9 && (poly_length(&sq, true) - 60.0).abs() < 1e-9);
    }
    #[test]
    fn export_dxf_kml() {
        let pts = vec![
            json!({"name":"P1","code":"patok","n":9300000.0,"e":700000.0,"z":12.0,"lat":-6.2,"lon":106.8,"h":40.0,"rover":"R1","geom":"polygon","feature":"PL1"}),
            json!({"name":"P2","code":"","n":9300010.0,"e":700000.0,"z":12.5,"lat":-6.1999,"lon":106.8,"h":40.0,"rover":"R1","geom":"polygon","feature":"PL1"}),
            json!({"name":"P3","code":"","n":9300010.0,"e":700010.0,"z":13.0,"lat":-6.1999,"lon":106.8001,"h":40.0,"rover":"R1","geom":"polygon","feature":"PL1"}),
        ];
        let d = export_dxf(&pts);
        assert!(d.contains("POLYGON") == false && d.matches("\r\nVERTEX\r\n").count() == 3 && d.contains("POLIGON_PL1") && d.ends_with("EOF\r\n"));
        let k = export_kml(&pts, "uji <1>");
        assert!(k.contains("<Polygon>") && k.contains("uji &lt;1&gt;") && k.matches("<Placemark>").count() == 4);
    }
    #[test]
    fn base64_round_trip() {
        for s in ["", "a", "ab", "abc", "abcd", "halo dunia"] {
            assert_eq!(b64_decode(&b64_encode(s.as_bytes())).unwrap(), s.as_bytes());
        }
        assert_eq!(b64_encode(b"halo"), "aGFsbw==");
    }
}
