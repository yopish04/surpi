//! A simulated GNSS receiver (the original's "Demo" connection type).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Solution {
    None,
    Single,
    Dgps,
    Float,
    Fixed,
}

impl Solution {
    pub fn label(&self) -> &'static str {
        match self {
            Solution::None => "No Position",
            Solution::Single => "Single",
            Solution::Dgps => "DGPS",
            Solution::Float => "Float",
            Solution::Fixed => "Fixed",
        }
    }
    pub fn rank(&self) -> u8 {
        match self {
            Solution::None => 0,
            Solution::Single => 1,
            Solution::Dgps => 2,
            Solution::Float => 3,
            Solution::Fixed => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Constellation {
    Gps,
    Glonass,
    Bds,
    Galileo,
}

impl Constellation {
    pub fn tag(&self) -> &'static str {
        match self {
            Constellation::Gps => "G",
            Constellation::Glonass => "R",
            Constellation::Bds => "C",
            Constellation::Galileo => "E",
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Constellation::Gps => "GPS",
            Constellation::Glonass => "GLONASS",
            Constellation::Bds => "BDS",
            Constellation::Galileo => "Galileo",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Sat {
    pub sys: Constellation,
    pub prn: u32,
    pub elevation: f64,
    pub azimuth: f64,
    pub snr1: f64,
    pub snr2: f64,
    pub used: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkMode {
    Rover,
    Base,
    Static,
}

impl WorkMode {
    pub fn label(&self) -> &'static str {
        match self {
            WorkMode::Rover => "Rover",
            WorkMode::Base => "Base",
            WorkMode::Static => "Static",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataLink {
    InternalRadio,
    PhoneNetwork,
    DeviceNetwork,
    External,
}

impl DataLink {
    pub fn label(&self) -> &'static str {
        match self {
            DataLink::InternalRadio => "Internal Radio",
            DataLink::PhoneNetwork => "Phone Network (CORS)",
            DataLink::DeviceNetwork => "Device Network",
            DataLink::External => "External Radio",
        }
    }
}

pub struct Receiver {
    pub connected: bool,
    pub lat: f64,
    pub lon: f64,
    pub h: f64,
    /// Offset of the antenna from its start, metres north / east, moved by the person.
    pub walk_n: f64,
    pub walk_e: f64,
    pub solution: Solution,
    pub hrms: f64,
    pub vrms: f64,
    pub pdop: f64,
    pub hdop: f64,
    pub vdop: f64,
    pub age: f64,
    pub sats: Vec<Sat>,
    pub mode: WorkMode,
    pub link: DataLink,
    pub elevation_mask: f64,
    pub time_s: f64,
    seed: u64,
    noise_n: f64,
    noise_e: f64,
    noise_h: f64,
    since_reset: f64,
    pub serial: String,
    pub firmware: String,
}

pub const START_LAT: f64 = -6.175392;
pub const START_LON: f64 = 106.827153;
pub const START_H: f64 = 32.4;

impl Receiver {
    pub fn new() -> Self {
        let mut r = Self {
            connected: false,
            lat: START_LAT,
            lon: START_LON,
            h: START_H,
            walk_n: 0.0,
            walk_e: 0.0,
            solution: Solution::None,
            hrms: 0.0,
            vrms: 0.0,
            pdop: 0.0,
            hdop: 0.0,
            vdop: 0.0,
            age: 0.0,
            sats: Vec::new(),
            mode: WorkMode::Rover,
            link: DataLink::PhoneNetwork,
            elevation_mask: 10.0,
            time_s: 0.0,
            seed: 0x9E3779B97F4A7C15,
            noise_n: 0.0,
            noise_e: 0.0,
            noise_h: 0.0,
            since_reset: 0.0,
            serial: "DEMO-000000".into(),
            firmware: "Demo 1.0".into(),
        };
        r.make_sats();
        r
    }

    fn rnd(&mut self) -> f64 {
        // xorshift64*
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn gauss(&mut self) -> f64 {
        let u1 = self.rnd().max(1e-12);
        let u2 = self.rnd();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }

    fn make_sats(&mut self) {
        let mut sats = Vec::new();
        let plan = [
            (Constellation::Gps, [2u32, 5, 12, 13, 15, 18, 24, 25, 29].as_slice()),
            (Constellation::Glonass, [1u32, 7, 8, 17, 23].as_slice()),
            (Constellation::Bds, [6u32, 9, 14, 19, 20, 22, 28, 32, 39].as_slice()),
            (Constellation::Galileo, [3u32, 8, 13, 15, 27].as_slice()),
        ];
        for (sys, prns) in plan {
            for &prn in prns {
                let el = 5.0 + self.rnd() * 80.0;
                let az = self.rnd() * 360.0;
                sats.push(Sat {
                    sys,
                    prn,
                    elevation: el,
                    azimuth: az,
                    snr1: 0.0,
                    snr2: 0.0,
                    used: false,
                });
            }
        }
        self.sats = sats;
    }

    pub fn connect(&mut self) {
        self.connected = true;
        self.since_reset = 0.0;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
        self.solution = Solution::None;
    }

    /// Restart positioning: the solution starts over from Single.
    pub fn reset_position(&mut self) {
        self.since_reset = 0.0;
    }

    pub fn sats_used(&self) -> usize {
        self.sats.iter().filter(|s| s.used).count()
    }

    pub fn sats_visible(&self) -> usize {
        self.sats.iter().filter(|s| s.elevation > 0.0).count()
    }

    pub fn step(&mut self, dt: f64) {
        self.time_s += dt;
        if !self.connected {
            self.solution = Solution::None;
            return;
        }
        self.since_reset += dt;
        // solution convergence after connecting / reset (estimated timings)
        self.solution = if self.mode == WorkMode::Static {
            Solution::Single
        } else if self.mode == WorkMode::Base {
            Solution::Single
        } else if self.since_reset < 1.5 {
            Solution::Single
        } else if self.since_reset < 3.0 {
            Solution::Dgps
        } else if self.since_reset < 5.0 {
            Solution::Float
        } else {
            Solution::Fixed
        };
        let (h_sigma, v_sigma) = match self.solution {
            Solution::Fixed => (0.008, 0.015),
            Solution::Float => (0.25, 0.4),
            Solution::Dgps => (0.6, 1.0),
            Solution::Single => (1.8, 3.0),
            Solution::None => (0.0, 0.0),
        };
        // slowly wandering noise (first-order Gauss-Markov)
        let k = (dt / 2.0).min(1.0);
        let (g1, g2, g3) = (self.gauss(), self.gauss(), self.gauss());
        self.noise_n += k * (g1 * h_sigma * 0.7 - self.noise_n);
        self.noise_e += k * (g2 * h_sigma * 0.7 - self.noise_e);
        self.noise_h += k * (g3 * v_sigma * 0.7 - self.noise_h);
        let m_per_deg_lat = 110_574.0;
        let m_per_deg_lon = 111_320.0 * (START_LAT.to_radians()).cos();
        self.lat = START_LAT + (self.walk_n + self.noise_n) / m_per_deg_lat;
        self.lon = START_LON + (self.walk_e + self.noise_e) / m_per_deg_lon;
        self.h = START_H + self.noise_h;
        let j = 1.0 + 0.15 * self.gauss();
        self.hrms = h_sigma * j.abs();
        self.vrms = v_sigma * j.abs();
        self.age = match self.solution {
            Solution::Fixed | Solution::Float | Solution::Dgps => 1.0,
            _ => 0.0,
        };
        // satellites drift across the sky
        let mask = self.elevation_mask;
        let t = self.time_s;
        let mut used = 0;
        let mut noise = Vec::with_capacity(self.sats.len() * 2);
        for _ in 0..self.sats.len() {
            noise.push(self.gauss());
            noise.push(self.gauss());
        }
        for (i, s) in self.sats.iter_mut().enumerate() {
            s.azimuth = (s.azimuth + dt * 0.05 * (1.0 + (i % 3) as f64 * 0.3)) % 360.0;
            let base = 30.0 + 18.0 * (s.elevation / 90.0);
            s.snr1 = (base + 12.0 + noise[i * 2] * 0.8).clamp(10.0, 55.0);
            s.snr2 = (base + 6.0 + noise[i * 2 + 1] * 0.8).clamp(10.0, 52.0);
            s.used = s.elevation >= mask && (i as f64 + t * 0.0).sin() > -0.9;
            if s.used {
                used += 1;
            }
        }
        let used = used.max(4) as f64;
        self.pdop = (12.0 / used.sqrt()).max(0.9);
        self.hdop = self.pdop * 0.55;
        self.vdop = self.pdop * 0.83;
    }
}
