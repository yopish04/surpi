//! Geodesy and COGO math, written from the rules in MECHANICS.md.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const DEG: f64 = PI / 180.0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Ellipsoid {
    pub name: String,
    pub a: f64,
    pub inv_f: f64,
}

impl Ellipsoid {
    pub fn new(name: &str, a: f64, inv_f: f64) -> Self {
        Self { name: name.into(), a, inv_f }
    }
    pub fn f(&self) -> f64 {
        1.0 / self.inv_f
    }
    /// First eccentricity squared: e2 = 2f - f^2.
    pub fn e2(&self) -> f64 {
        let f = self.f();
        2.0 * f - f * f
    }
    pub fn b(&self) -> f64 {
        self.a * (1.0 - self.f())
    }
    pub fn presets() -> Vec<Ellipsoid> {
        vec![
            Ellipsoid::new("WGS84", 6378137.0, 298.257223563),
            Ellipsoid::new("CGCS2000", 6378137.0, 298.257222101),
            Ellipsoid::new("Beijing54", 6378245.0, 298.3),
            Ellipsoid::new("Xian80", 6378140.0, 298.257),
            Ellipsoid::new("GRS80", 6378137.0, 298.257222101),
            Ellipsoid::new("International 1924", 6378388.0, 297.0),
        ]
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum ProjKind {
    GaussKruger,
    Utm,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Projection {
    pub kind: ProjKind,
    pub central_meridian: f64,
    pub false_northing: f64,
    pub false_easting: f64,
    pub scale: f64,
    pub origin_lat: f64,
    pub proj_height: f64,
}

impl Default for Projection {
    fn default() -> Self {
        Self {
            kind: ProjKind::GaussKruger,
            central_meridian: 0.0,
            false_northing: 0.0,
            false_easting: 500000.0,
            scale: 1.0,
            origin_lat: 0.0,
            proj_height: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CoordSystem {
    pub name: String,
    pub source: Ellipsoid,
    pub target: Ellipsoid,
    pub proj: Projection,
    /// Localization result: plane 4-parameter transform applied after the projection.
    #[serde(default)]
    pub four: Option<FourParam>,
    /// Localization height shift (m), added to elevations.
    #[serde(default)]
    pub dh: f64,
}

/// Plane similarity transform (the original's FourParameter): N' = dN + k(N cosθ − E sinθ),
/// E' = dE + k(N sinθ + E cosθ).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct FourParam {
    pub dn: f64,
    pub de: f64,
    pub rot_deg: f64,
    pub scale: f64,
}

impl FourParam {
    pub fn apply(&self, n: f64, e: f64) -> (f64, f64) {
        let (s, c) = (self.rot_deg * DEG).sin_cos();
        let k = self.scale;
        (self.dn + k * (n * c - e * s), self.de + k * (n * s + e * c))
    }
    pub fn back(&self, n: f64, e: f64) -> (f64, f64) {
        let (s, c) = (self.rot_deg * DEG).sin_cos();
        let k = self.scale;
        let (x, y) = ((n - self.dn) / k, (e - self.de) / k);
        (x * c + y * s, -x * s + y * c)
    }
    /// Least-squares fit from (source N, E) → (target N, E) pairs, as
    /// FourParameter_Calculate_DefaultMode (0x62c30): centre both sets on their means,
    /// rotation = atan2(b, a), scale = √(a² + b²); a lone point gives a pure shift.
    pub fn fit(pairs: &[((f64, f64), (f64, f64))]) -> Option<FourParam> {
        if pairs.is_empty() {
            return None;
        }
        let n = pairs.len() as f64;
        let (mut sn, mut se, mut tn, mut te) = (0.0, 0.0, 0.0, 0.0);
        for ((a, b), (c, d)) in pairs {
            sn += a;
            se += b;
            tn += c;
            te += d;
        }
        let (sn, se, tn, te) = (sn / n, se / n, tn / n, te / n);
        let (mut aa, mut bb, mut ss) = (0.0, 0.0, 0.0);
        for ((a, b), (c, d)) in pairs {
            let (x, y, xx, yy) = (a - sn, b - se, c - tn, d - te);
            aa += x * xx + y * yy;
            bb += x * yy - y * xx;
            ss += x * x + y * y;
        }
        if pairs.len() == 1 || ss < 1e-6 {
            return Some(FourParam { dn: tn - sn, de: te - se, rot_deg: 0.0, scale: 1.0 });
        }
        let (a, b) = (aa / ss, bb / ss);
        let rot = b.atan2(a);
        let k = (a * a + b * b).sqrt();
        let (s, c) = rot.sin_cos();
        Some(FourParam {
            dn: tn - k * (c * sn - s * se),
            de: te - k * (s * sn + c * se),
            rot_deg: rot * 180.0 / PI,
            scale: k,
        })
    }
}

impl CoordSystem {
    /// The project template used for new projects (UTM zone from longitude).
    pub fn for_location(lat: f64, lon: f64) -> Self {
        let zone = (((lon + 180.0) / 6.0).floor() as i32 + 1).clamp(1, 60);
        let cm = zone as f64 * 6.0 - 183.0;
        let south = lat < 0.0;
        Self {
            name: format!("UTM {}{}", zone, if south { "S" } else { "N" }),
            source: Ellipsoid::new("WGS84", 6378137.0, 298.257223563),
            target: Ellipsoid::new("WGS84", 6378137.0, 298.257223563),
            proj: Projection {
                kind: ProjKind::Utm,
                central_meridian: cm,
                false_northing: if south { 10_000_000.0 } else { 0.0 },
                false_easting: 500000.0,
                scale: 0.9996,
                origin_lat: 0.0,
                proj_height: 0.0,
            },
            four: None,
            dh: 0.0,
        }
    }

    /// Projected grid without the localization.
    pub fn to_plane(&self, lat: f64, lon: f64, h: f64) -> (f64, f64, f64) {
        let (n, e) = gauss_forward(&self.target, &self.proj, lat, lon);
        (n, e, h)
    }

    pub fn to_grid(&self, lat: f64, lon: f64, h: f64) -> (f64, f64, f64) {
        let (mut n, mut e) = gauss_forward(&self.target, &self.proj, lat, lon);
        if let Some(f) = &self.four {
            (n, e) = f.apply(n, e);
        }
        (n, e, h + self.dh)
    }

    pub fn to_geo(&self, n: f64, e: f64, h: f64) -> (f64, f64, f64) {
        let (n, e) = match &self.four {
            Some(f) => f.back(n, e),
            None => (n, e),
        };
        let (lat, lon) = gauss_inverse(&self.target, &self.proj, n, e);
        (lat, lon, h - self.dh)
    }
}

/// Geodetic (deg, deg, m) to Earth-centred XYZ.
pub fn blh_to_xyz(ell: &Ellipsoid, lat: f64, lon: f64, h: f64) -> (f64, f64, f64) {
    let e2 = ell.e2();
    let b = lat * DEG;
    let l = lon * DEG;
    let n = ell.a / (1.0 - e2 * b.sin() * b.sin()).sqrt();
    let x = (n + h) * b.cos() * l.cos();
    let y = (n + h) * b.cos() * l.sin();
    let z = (n * (1.0 - e2) + h) * b.sin();
    (x, y, z)
}

/// Earth-centred XYZ to geodetic (deg, deg, m), iterative.
pub fn xyz_to_blh(ell: &Ellipsoid, x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let e2 = ell.e2();
    let p = (x * x + y * y).sqrt();
    let lon = y.atan2(x);
    let mut lat = z.atan2(p * (1.0 - e2));
    let mut h = 0.0;
    for _ in 0..12 {
        let n = ell.a / (1.0 - e2 * lat.sin() * lat.sin()).sqrt();
        h = p / lat.cos() - n;
        lat = z.atan2(p * (1.0 - e2 * n / (n + h)));
    }
    (lat / DEG, lon / DEG, h)
}

fn meridian_arc(a: f64, e2: f64, phi: f64) -> f64 {
    let e4 = e2 * e2;
    let e6 = e4 * e2;
    let e8 = e6 * e2;
    let m0 = 1.0 - e2 / 4.0 - 3.0 * e4 / 64.0 - 5.0 * e6 / 256.0 - 175.0 * e8 / 16384.0;
    let m2 = 3.0 / 8.0 * (e2 + e4 / 4.0 + 15.0 * e6 / 128.0 - 455.0 * e8 / 4096.0);
    let m4 = 15.0 / 256.0 * (e4 + 3.0 * e6 / 4.0 - 77.0 * e8 / 128.0);
    let m6 = 35.0 / 3072.0 * (e6 - 41.0 * e8 / 32.0);
    let m8 = -315.0 / 131072.0 * e8;
    a * (m0 * phi - m2 * (2.0 * phi).sin() + m4 * (4.0 * phi).sin() - m6 * (6.0 * phi).sin()
        + m8 * (8.0 * phi).sin())
}

/// Semi-major axis raised to the projection height, as the original's Gauss routine does
/// when a projection height is set.
fn effective_a(ell: &Ellipsoid, p: &Projection, lat_rad: f64) -> f64 {
    if p.proj_height.abs() > 1e-9 {
        let e2 = ell.e2();
        ell.a + (1.0 - e2 * lat_rad.sin().powi(2)) * p.proj_height / (1.0 - e2).sqrt()
    } else {
        ell.a
    }
}

/// Transverse Mercator (Gauss-Krüger / UTM) forward: returns (Northing, Easting).
pub fn gauss_forward(ell: &Ellipsoid, p: &Projection, lat: f64, lon: f64) -> (f64, f64) {
    let phi = lat * DEG;
    let a = effective_a(ell, p, phi);
    let e2 = ell.e2();
    let ep2 = e2 / (1.0 - e2);
    let k0 = p.scale;
    let dl = (lon - p.central_meridian) * DEG;
    let (s, c) = (phi.sin(), phi.cos());
    let t = phi.tan();
    let t2 = t * t;
    let eta2 = ep2 * c * c;
    let n = a / (1.0 - e2 * s * s).sqrt();
    let aa = dl * c;
    let m = meridian_arc(a, e2, phi) - meridian_arc(a, e2, p.origin_lat * DEG);
    let a2 = aa * aa;
    let northing = p.false_northing
        + k0 * (m
            + n * t
                * (a2 / 2.0
                    + (5.0 - t2 + 9.0 * eta2 + 4.0 * eta2 * eta2) * a2 * a2 / 24.0
                    + (61.0 - 58.0 * t2 + t2 * t2 + 600.0 * eta2 - 330.0 * ep2) * a2 * a2 * a2
                        / 720.0));
    let easting = p.false_easting
        + k0 * n
            * (aa
                + (1.0 - t2 + eta2) * a2 * aa / 6.0
                + (5.0 - 18.0 * t2 + t2 * t2 + 72.0 * eta2 - 58.0 * ep2) * a2 * a2 * aa / 120.0);
    (northing, easting)
}

/// Transverse Mercator inverse: (Northing, Easting) to (lat, lon) degrees.
pub fn gauss_inverse(ell: &Ellipsoid, p: &Projection, northing: f64, easting: f64) -> (f64, f64) {
    let e2 = ell.e2();
    let a = effective_a(ell, p, p.origin_lat * DEG);
    let ep2 = e2 / (1.0 - e2);
    let k0 = p.scale;
    let m = meridian_arc(a, e2, p.origin_lat * DEG) + (northing - p.false_northing) / k0;
    // footpoint latitude by iteration
    let mut phi1 = m / a;
    for _ in 0..20 {
        let f = meridian_arc(a, e2, phi1) - m;
        let d = a * (1.0 - e2) / (1.0 - e2 * phi1.sin().powi(2)).powf(1.5);
        phi1 -= f / d;
        if f.abs() < 1e-6 {
            break;
        }
    }
    let (s, c) = (phi1.sin(), phi1.cos());
    let t = phi1.tan();
    let t2 = t * t;
    let eta2 = ep2 * c * c;
    let n1 = a / (1.0 - e2 * s * s).sqrt();
    let r1 = a * (1.0 - e2) / (1.0 - e2 * s * s).powf(1.5);
    let d = (easting - p.false_easting) / (n1 * k0);
    let d2 = d * d;
    let lat = phi1
        - (n1 * t / r1)
            * (d2 / 2.0
                - (5.0 + 3.0 * t2 + 10.0 * eta2 - 4.0 * eta2 * eta2 - 9.0 * ep2) * d2 * d2 / 24.0
                + (61.0 + 90.0 * t2 + 298.0 * eta2 + 45.0 * t2 * t2 - 252.0 * ep2 - 3.0 * eta2 * eta2)
                    * d2 * d2 * d2
                    / 720.0);
    let lon = (d - (1.0 + 2.0 * t2 + eta2) * d2 * d / 6.0
        + (5.0 - 2.0 * eta2 + 28.0 * t2 - 3.0 * eta2 * eta2 + 8.0 * ep2 + 24.0 * t2 * t2)
            * d2 * d2 * d
            / 120.0)
        / c;
    (lat / DEG, p.central_meridian + lon / DEG)
}

/// Azimuth (degrees 0..360, from North clockwise) and horizontal distance between two grid points.
pub fn inverse(n1: f64, e1: f64, n2: f64, e2: f64) -> (f64, f64) {
    let dn = n2 - n1;
    let de = e2 - e1;
    let mut az = de.atan2(dn) / DEG;
    if az < 0.0 {
        az += 360.0;
    }
    (az, (dn * dn + de * de).sqrt())
}

/// Point from a start point, azimuth (deg) and horizontal distance.
pub fn forward(n: f64, e: f64, az_deg: f64, dist: f64) -> (f64, f64) {
    let a = az_deg * DEG;
    (n + dist * a.cos(), e + dist * a.sin())
}

/// Shoelace area (m²) and closed perimeter (m) of a polygon given as (N, E).
pub fn area_perimeter(pts: &[(f64, f64)]) -> (f64, f64) {
    if pts.len() < 2 {
        return (0.0, 0.0);
    }
    let mut s = 0.0;
    let mut per = 0.0;
    for i in 0..pts.len() {
        let (n1, e1) = pts[i];
        let (n2, e2) = pts[(i + 1) % pts.len()];
        s += e1 * n2 - e2 * n1;
        per += ((n2 - n1).powi(2) + (e2 - e1).powi(2)).sqrt();
    }
    if pts.len() == 2 {
        per /= 1.0;
    }
    ((s / 2.0).abs(), per)
}

/// Intersection of line P1-P2 with line P3-P4 (N, E). None when parallel.
pub fn intersect(p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), p4: (f64, f64)) -> Option<(f64, f64)> {
    let d1 = (p2.0 - p1.0, p2.1 - p1.1);
    let d2 = (p4.0 - p3.0, p4.1 - p3.1);
    let den = d1.0 * d2.1 - d1.1 * d2.0;
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((p3.0 - p1.0) * d2.1 - (p3.1 - p1.1) * d2.0) / den;
    Some((p1.0 + t * d1.0, p1.1 + t * d1.1))
}

/// Point at distance da from A and db from B; `left` picks the side left of A→B.
pub fn distance_intersect(a: (f64, f64), b: (f64, f64), da: f64, db: f64, left: bool) -> Option<(f64, f64)> {
    let (az, d) = inverse(a.0, a.1, b.0, b.1);
    if d <= 0.0 || da + db < d || (da - db).abs() > d {
        return None;
    }
    let along = (da * da - db * db + d * d) / (2.0 * d);
    let h = (da * da - along * along).max(0.0).sqrt();
    let (fn_, fe) = forward(a.0, a.1, az, along);
    Some(forward(fn_, fe, az + if left { -90.0 } else { 90.0 }, h))
}

/// Forward intersection: angle α measured at A from A→B, β at B from B→A, P on the chosen side.
pub fn angle_intersect(a: (f64, f64), b: (f64, f64), alpha: f64, beta: f64, left: bool) -> Option<(f64, f64)> {
    let (az, _) = inverse(a.0, a.1, b.0, b.1);
    let s = if left { -1.0 } else { 1.0 };
    let az_a = az + s * alpha;
    let az_b = az + 180.0 - s * beta;
    let a2 = forward(a.0, a.1, az_a, 1000.0);
    let b2 = forward(b.0, b.1, az_b, 1000.0);
    intersect(a, a2, b, b2)
}

/// Position of P relative to the line A->B: (station along the line from A, offset; right positive).
pub fn station_offset(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> (f64, f64) {
    let (dn, de) = (b.0 - a.0, b.1 - a.1);
    let len = (dn * dn + de * de).sqrt().max(1e-12);
    let (un, ue) = (dn / len, de / len);
    let (pn, pe) = (p.0 - a.0, p.1 - a.1);
    let station = pn * un + pe * ue;
    let offset = pe * un - pn * ue; // right of the direction of travel is positive
    (station, offset)
}

/// Degrees to "DDD°MM'SS.ssss\"".
pub fn dms(deg: f64, decimals: usize) -> String {
    let sign = if deg < 0.0 { "-" } else { "" };
    let mut v = deg.abs();
    let mut d = v.floor();
    v = (v - d) * 60.0;
    let mut m = v.floor();
    let mut s = (v - m) * 60.0;
    let lim = 60.0 - 0.5 * 10f64.powi(-(decimals as i32));
    if s >= lim {
        s = 0.0;
        m += 1.0;
    }
    if m >= 60.0 {
        m = 0.0;
        d += 1.0;
    }
    format!("{sign}{}°{:02}'{:0w$.p$}\"", d as i64, m as i64, s, w = decimals + 3, p = decimals)
}

/// Lat with N/S suffix in DMS.
pub fn lat_str(lat: f64) -> String {
    format!("{}{}", dms(lat.abs(), 5), if lat < 0.0 { "S" } else { "N" })
}

pub fn lon_str(lon: f64) -> String {
    format!("{}{}", dms(lon.abs(), 5), if lon < 0.0 { "W" } else { "E" })
}

/// Parse "dd.mmss" (surveying form), "d m s" or "d°m's\"" into decimal degrees.
pub fn parse_angle(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let neg = t.starts_with('-');
    let cleaned: String = t
        .trim_start_matches('-')
        .chars()
        .map(|c| if c.is_ascii_digit() || c == '.' { c } else { ' ' })
        .collect();
    let parts: Vec<f64> = cleaned.split_whitespace().filter_map(|p| p.parse().ok()).collect();
    let v = match parts.len() {
        1 => parts[0],
        2 => parts[0] + parts[1] / 60.0,
        3 => parts[0] + parts[1] / 60.0 + parts[2] / 3600.0,
        _ => return None,
    };
    Some(if neg { -v } else { v })
}

/// "dd.mmss" (degrees.minutesseconds) to decimal degrees.
pub fn dmmss_to_deg(v: f64) -> f64 {
    let sign = v.signum();
    let a = v.abs();
    let d = a.floor();
    let rest = (a - d) * 100.0;
    let m = (rest + 1e-9).floor();
    let s = (rest - m) * 100.0;
    sign * (d + m / 60.0 + s / 3600.0)
}

pub fn deg_to_dmmss(v: f64) -> f64 {
    let sign = v.signum();
    let a = v.abs();
    let d = a.floor();
    let mf = (a - d) * 60.0;
    let m = mf.floor();
    let s = (mf - m) * 60.0;
    sign * (d + m / 100.0 + s / 10000.0)
}

/// Great-circle (haversine on the mean sphere of the ellipsoid) distance in metres.
pub fn great_circle(ell: &Ellipsoid, lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = (2.0 * ell.a + ell.b()) / 3.0;
    let (p1, p2) = (lat1 * DEG, lat2 * DEG);
    let dp = p2 - p1;
    let dl = (lon2 - lon1) * DEG;
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * h.sqrt().asin()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let cs = CoordSystem::for_location(-6.2, 106.8166);
        let (n, e, _) = cs.to_grid(-6.2, 106.8166, 0.0);
        let (lat, lon, _) = cs.to_geo(n, e, 0.0);
        assert!((lat + 6.2).abs() < 1e-8);
        assert!((lon - 106.8166).abs() < 1e-8);
        let ell = Ellipsoid::presets()[0].clone();
        let (x, y, z) = blh_to_xyz(&ell, -6.2, 106.8, 30.0);
        let (b, l, h) = xyz_to_blh(&ell, x, y, z);
        assert!((b + 6.2).abs() < 1e-9 && (l - 106.8).abs() < 1e-9 && (h - 30.0).abs() < 1e-4);
    }
    #[test]
    fn four_param_fit() {
        let truth = FourParam { dn: 120.5, de: -40.25, rot_deg: 0.75, scale: 1.0002 };
        let src = [(1000.0, 2000.0), (1200.0, 2100.0), (1100.0, 2350.0), (900.0, 2200.0)];
        let pairs: Vec<_> = src.iter().map(|&(n, e)| ((n, e), truth.apply(n, e))).collect();
        let f = FourParam::fit(&pairs).unwrap();
        assert!((f.dn - truth.dn).abs() < 1e-6 && (f.de - truth.de).abs() < 1e-6);
        assert!((f.rot_deg - truth.rot_deg).abs() < 1e-9 && (f.scale - truth.scale).abs() < 1e-12);
        let (n, e) = f.back(truth.apply(1050.0, 2075.0).0, truth.apply(1050.0, 2075.0).1);
        assert!((n - 1050.0).abs() < 1e-6 && (e - 2075.0).abs() < 1e-6);
    }
    #[test]
    fn intersections() {
        let p = distance_intersect((0.0, 0.0), (0.0, 10.0), 5.0, 5.0f64.hypot(0.0) * 1.0, true);
        assert!(p.is_some());
        let q = angle_intersect((0.0, 0.0), (0.0, 10.0), 45.0, 45.0, true).unwrap();
        assert!((q.0 - 5.0).abs() < 1e-9 && (q.1 - 5.0).abs() < 1e-9);
    }
    #[test]
    fn utm_reference() {
        // Known: lat 0, lon 105 on zone 48 -> E 500000, N 10000000 (south hemisphere convention)
        let cs = CoordSystem::for_location(-1.0, 105.0);
        let (n, e, _) = cs.to_grid(0.0, 105.0, 0.0);
        assert!((e - 500000.0).abs() < 1e-6);
        assert!((n - 10_000_000.0).abs() < 1e-6);
    }
}
