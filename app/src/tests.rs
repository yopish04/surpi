//! Checks of the file formats and the surface maths.

use crate::files::*;
use crate::model::*;
use crate::surface::*;

const BOX_STR: &str = "box ,23-Feb-94, ,
0, 0.000, 0.000, 0.000, 0.000, 0.000, 0.000
1, 0.000, 0.000, 0.000,
1, 100.000, 0.000, 0.000,
1, 100.000, 100.000, 0.000,
1, 0.000, 100.000, 0.000,
1, 0.000, 0.000, 0.000,
0, 0.000, 0.000, 0.000,
2, 0.000, 0.000, 100.000,
2, 100.000, 0.000, 100.000,
2, 100.000, 100.000, 100.000,
2, 0.000, 100.000, 100.000,
2, 0.000, 0.000, 100.000,
0, 0.000, 0.000, 0.000,
0, 0.000, 0.000, 0.000, END
";

#[test]
fn reads_string_file() {
    let f = parse_str(BOX_STR);
    assert_eq!(f.segments.len(), 2);
    assert_eq!(f.segments[0].string, 1);
    assert_eq!(f.segments[1].pts[0].p.z, 100.0);
    assert!(f.segments[0].is_closed());
    // point numbers include the null records
    assert_eq!(f.point_table.len(), 13);
    assert!(f.point_table[5].is_none());
    assert_eq!(f.point_table[6], Some(P3::new(0.0, 0.0, 100.0)));
}

#[test]
fn y_comes_before_x() {
    let f = parse_str("a,b,,c,d\n0, 0,0,0,0,0,0\n5, 7000.5, 2100.25, 150.0, ore, grade 2\n0, 0.000, 0.000, 0.000, END\n");
    let p = &f.segments[0].pts[0];
    assert_eq!(p.p.y, 7000.5);
    assert_eq!(p.p.x, 2100.25);
    assert_eq!(p.desc, "ore,grade 2");
}

#[test]
fn area_sign_follows_direction() {
    let mut s = Segment { string: 1, pts: vec![] };
    for (x, y) in [(0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 0.0), (0.0, 0.0)] {
        s.pts.push(Point::new(x, y, 0.0));
    }
    // 0,0 -> north -> east -> south is clockwise
    assert!((s.signed_area() - 100.0).abs() < 1e-9);
    assert_eq!(s.direction(), "clockwise");
    s.pts.reverse();
    assert!((s.signed_area() + 100.0).abs() < 1e-9);
    assert!((s.len2d() - 40.0).abs() < 1e-9);
}

#[test]
fn bearing_is_clockwise_from_north() {
    let a = P3::new(0.0, 0.0, 0.0);
    assert!((bearing_deg(&a, &P3::new(1.0, 0.0, 0.0)) - 90.0).abs() < 1e-9);
    assert!((bearing_deg(&a, &P3::new(0.0, -1.0, 0.0)) - 180.0).abs() < 1e-9);
    assert_eq!(to_dddmmss(45.5), "45.3000");
}

#[test]
fn box_dtm_round_trip_and_volume() {
    let dir = std::env::temp_dir().join(format!("strata_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // close the box with triangles over its 8 corners
    let f = parse_str(BOX_STR);
    let c = |x: f64, y: f64, z: f64| P3::new(x, y, z);
    let verts = vec![
        c(0., 0., 0.), c(100., 0., 0.), c(100., 100., 0.), c(0., 100., 0.),
        c(0., 0., 100.), c(100., 0., 100.), c(100., 100., 100.), c(0., 100., 100.),
    ];
    let tris = vec![
        [0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4],
        [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7],
    ];
    let mut layer = Layer::new("box");
    layer.segments = f.segments;
    layer.dtm = Some(Dtm { verts, tris });
    let d = layer.dtm.as_ref().unwrap();
    assert!((d.closed_volume() - 1_000_000.0).abs() < 1e-6);
    assert!((d.surface_area() - 60_000.0).abs() < 1e-6);
    let written = save_layer(&mut layer, &dir.join("box1.str")).unwrap();
    assert_eq!(written.len(), 2);
    let back = load_layer(&dir.join("box1.dtm")).unwrap();
    let bd = back.dtm.unwrap();
    assert_eq!(bd.tris.len(), 12);
    assert!((bd.closed_volume() - 1_000_000.0).abs() < 1e-6);
    let text = std::fs::read_to_string(dir.join("box1.str")).unwrap();
    assert!(text.trim_end().ends_with("0, 0.000, 0.000, 0.000, END"));
    assert!(text.contains("1, 0.000, 100.000, 0.000,"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dtm_volume_to_plane() {
    // a flat square at z = 10 over 0..100: 100 000 m3 above z = 0
    let mut s = Segment { string: 1, pts: vec![] };
    for (x, y) in [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)] {
        s.pts.push(Point::new(x, y, 10.0));
    }
    let r = create_dtm(&[s], false, None).unwrap();
    assert_eq!(r.dtm.tris.len(), 2);
    let (above, below, area) = volume_to_plane(&r.dtm, 0.0);
    assert!((above - 100_000.0).abs() < 1e-6);
    assert!(below.abs() < 1e-9);
    assert!((area - 10_000.0).abs() < 1e-6);
    let (a2, b2, _) = volume_to_plane(&r.dtm, 15.0);
    assert!(a2.abs() < 1e-9 && (b2 - 50_000.0).abs() < 1e-6);
}

#[test]
fn sloped_volume_split_by_plane() {
    // plane rising from z=0 at x=0 to z=10 at x=10 over a 10x10 square: half above z=5 holds 125
    let mut s = Segment { string: 1, pts: vec![] };
    for (x, y, z) in [(0.0, 0.0, 0.0), (10.0, 0.0, 10.0), (10.0, 10.0, 10.0), (0.0, 10.0, 0.0)] {
        s.pts.push(Point::new(x, y, z));
    }
    let r = create_dtm(&[s], false, None).unwrap();
    let (above, below, _) = volume_to_plane(&r.dtm, 5.0);
    assert!((above - 125.0).abs() < 1e-6, "{above}");
    assert!((below - 125.0).abs() < 1e-6, "{below}");
}

#[test]
fn contours_and_cut_fill() {
    let mut s = Segment { string: 1, pts: vec![] };
    for (x, y, z) in [(0.0, 0.0, 0.0), (10.0, 0.0, 10.0), (10.0, 10.0, 10.0), (0.0, 10.0, 0.0)] {
        s.pts.push(Point::new(x, y, z));
    }
    let slope = create_dtm(&[s], false, None).unwrap().dtm;
    let lines = contours(&slope, 5.0, 1.0, 9.0);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].1.iter().all(|p| (p.x - 5.0).abs() < 1e-9));
    let mut f = Segment { string: 1, pts: vec![] };
    for (x, y) in [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)] {
        f.pts.push(Point::new(x, y, 5.0));
    }
    let flat = create_dtm(&[f], false, None).unwrap().dtm;
    let r = cut_fill(&slope, &flat, 0.1);
    assert!((r.cut - 125.0).abs() < 1.0, "{}", r.cut);
    assert!((r.fill - 125.0).abs() < 1.0, "{}", r.fill);
}

#[test]
fn range_syntax_like_the_original() {
    use crate::edit::parse_range;
    assert_eq!(parse_range("7"), Some(vec![7]));
    assert_eq!(parse_range("1,8"), Some((1..=8).collect()));
    assert_eq!(parse_range("1,10,2"), Some(vec![1, 3, 5, 7, 9]));
    assert_eq!(parse_range("150,120,-10"), Some(vec![150, 140, 130, 120]));
    assert_eq!(parse_range("4200;4225"), Some(vec![4200, 4225]));
    assert_eq!(parse_range("1,5;23"), Some(vec![1, 2, 3, 4, 5, 23]));
    assert_eq!(parse_range("abc"), None);
}

#[test]
fn maths_expressions() {
    use crate::edit_forms::apply_maths;
    let mut p = Point { p: P3::new(10.0, 20.0, 100.0), desc: "5,7".into() };
    apply_maths(&mut p, "z", "z*2.5").unwrap();
    assert!((p.p.z - 250.0).abs() < 1e-9);
    apply_maths(&mut p, "x", "X-240.937").unwrap();
    assert!((p.p.x + 230.937).abs() < 1e-9);
    apply_maths(&mut p, "d3", "D1+D2").unwrap();
    assert_eq!(p.desc, "5,7,12.000");
    apply_maths(&mut p, "y", "(y+1)^2/3").unwrap();
    assert!((p.p.y - 147.0).abs() < 1e-9);
    assert!(apply_maths(&mut p, "z", "z+").is_err());
}

#[test]
fn smoothing_keeps_original_points() {
    use crate::edit_forms::smooth_segment;
    let mut s = Segment { string: 3, pts: vec![] };
    for (x, y) in [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0)] {
        s.pts.push(Point::new(x, y, 5.0));
    }
    let out = smooth_segment(&s, 4, false);
    assert_eq!(out.pts.len(), 4 * 4 + 1);
    assert!(out.is_closed());
    for k in 0..4 {
        assert_eq!(out.pts[k * 4].p, s.pts[k].p);
    }
}

fn seg_of(string: u32, xy: &[(f64, f64)]) -> Segment {
    Segment { string, pts: xy.iter().map(|&(x, y)| Point::new(x, y, 0.0)).collect() }
}

#[test]
fn graphical_break_removes_the_picked_line() {
    use crate::edit_breakjoin::break_segment;
    // open: line after point 2 removed -> two segments
    let s = seg_of(1, &[(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (3.0, 0.0)]);
    let r = break_segment(&s, 1);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].pts.len(), 2);
    assert_eq!(r[1].pts[0].p.x, 2.0);
    // closed square: removing the line 1->2 opens it, starting at 2 and ending at 1
    let c = seg_of(2, &[(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)]);
    let r = break_segment(&c, 1);
    assert_eq!(r.len(), 1);
    let xs: Vec<(f64, f64)> = r[0].pts.iter().map(|p| (p.p.x, p.p.y)).collect();
    assert_eq!(xs, vec![(1.0, 1.0), (1.0, 0.0), (0.0, 0.0), (0.0, 1.0)]);
    assert!(!r[0].is_closed());
    // removing the closing line opens it without reordering
    let r = break_segment(&c, 3);
    assert_eq!(r[0].pts.len(), 4);
    assert_eq!((r[0].pts[0].p.x, r[0].pts[0].p.y), (0.0, 0.0));
}

#[test]
fn graphical_join_uses_the_picked_ends() {
    use crate::edit_breakjoin::join_segments;
    let a = seg_of(1, &[(0.0, 0.0), (10.0, 0.0)]);
    let b = seg_of(1, &[(30.0, 0.0), (20.0, 0.0)]);
    // picks near a's end (10) and b's end (20): a stays, b is reversed
    let j = join_segments(&a, P3::new(9.0, 0.0, 0.0), &b, P3::new(21.0, 0.0, 0.0));
    let xs: Vec<f64> = j.pts.iter().map(|p| p.p.x).collect();
    assert_eq!(xs, vec![0.0, 10.0, 20.0, 30.0]);
    // picks near a's start (0) and b's start (30): a reversed, b kept
    let j = join_segments(&a, P3::new(1.0, 0.0, 0.0), &b, P3::new(29.0, 0.0, 0.0));
    let xs: Vec<f64> = j.pts.iter().map(|p| p.p.x).collect();
    assert_eq!(xs, vec![10.0, 0.0, 30.0, 20.0]);
}

#[test]
fn styles_like_the_original() {
    use crate::styles::*;
    let text = "STRINGS:\n\
default=ssi_label=yellow line,HGS_color=lines=text=edges=markers=yellow,HGS_line_pattern=|--->,HGS_line_weight=1\n\
2=ssi_label=,HGS_color=lines=text=edges=markers=blue,HGS_line_pattern=|--->\n\
12, 99, 10=ssi_label=,HGS_color=lines=text=edges=markers=r=0 g=0.6 b=0.8,HGS_line_pattern=|--->\n\
30001=ssi_label=dotted brown line,ssi_method=line,HGS_color=lines=text=edges=markers=r=0.698 g=0.584 b=0.29,HGS_line_pattern=(...),HGS_line_weight=3\n\
30002=ssi_label=polygon,ssi_method=polygon,HGS_color=lines=text=edges=markers=cyan,HGS_line_pattern=[---],HGS_color=faces=(diffuse=cyan,specular=white,gloss=5,transmission=grey),HGS_face_pattern=solid\n\
1=ssi_label=,ssi_method=marker|d1,HGS_color=lines=text=edges=markers=blue,HGS_marker_symbol=.,HGS_marker_size=0.5\n\
TRIOBJECTS:\n\
1=ssi_label=,HGS_color=lines=text=edges=markers=blue,HGS_color=faces=(diffuse=gold,specular=white,gloss=5)\n";
    let s = StyleSet::parse("t.ssi", text);
    assert_eq!(s.for_string(2).color, eframe::egui::Color32::BLUE);
    assert_eq!(s.for_string(52).color, eframe::egui::Color32::from_rgb(0, 153, 204));
    assert_eq!(s.for_string(53).color, eframe::egui::Color32::YELLOW, "not in a range: default");
    let dot = s.for_string(30001);
    assert_eq!(dot.pattern, Pattern::Dotted);
    assert_eq!(dot.weight, 3.0);
    assert!(s.for_string(30002).polygon);
    assert!(s.for_string(30002).face_alpha < 1.0);
    let m = s.for_string(1);
    assert!(m.markers && !m.line);
    assert_eq!(m.labels, vec![LabelField::D(1)]);
    assert_eq!(s.for_object(1).face, eframe::egui::Color32::from_rgb(255, 214, 0));
    // the built-in copy agrees with the program's default numbers
    let b = StyleSet::builtin();
    assert_eq!(b.for_string(1).color, eframe::egui::Color32::WHITE);
    assert_eq!(b.for_string(8).color, eframe::egui::Color32::RED);
    assert_eq!(b.for_string(18).color, b.for_string(9).color);
    assert_eq!(b.for_string(19).color, eframe::egui::Color32::YELLOW);
    // the program's own styles file, when installed
    let p = std::path::Path::new("C:\\Users\\Public\\GEOVIA\\Surpac\\662_x64\\share\\styles\\styles.ssi");
    if p.is_file() {
        let real = StyleSet::load(p).unwrap();
        for n in [1u32, 2, 3, 8, 17, 30000, 30002] {
            assert_eq!(real.for_string(n).color, b.for_string(n).color, "string {}", n);
        }
    }
}

#[test]
fn header_names_the_styles_file() {
    let f = parse_str("pit,28-Aug-01,,red_dtm.ssi\n0,0,0,0,0,0,0\n1,1,1,1,\n0, 0.000, 0.000, 0.000, END\n");
    assert_eq!(f.header.styles, "red_dtm.ssi");
    let g = parse_str("mod,07-Nov-00,Created using STR MATHS from s1.str,SSI_STYLES:styles.ssi\n0,0,0,0,0,0,0\n0, 0.000, 0.000, 0.000, END\n");
    assert_eq!(g.header.styles, "SSI_STYLES:styles.ssi");
    assert_eq!(g.header.purpose, "Created using STR MATHS from s1.str");
}

#[test]
fn demo_data_opens() {
    // every string and DTM file of the demo data the person supplied, when present
    let root = std::path::Path::new("../demo_data");
    if !root.is_dir() {
        return;
    }
    let mut stack = vec![root.to_path_buf()];
    let (mut ok, mut bad) = (0, Vec::new());
    let mut tris = 0usize;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext != "str" && ext != "dtm" {
                continue;
            }
            match load_layer(&p) {
                Ok(l) => {
                    ok += 1;
                    tris += l.dtm.as_ref().map(|d| d.tris.len()).unwrap_or(0);
                    if ext == "dtm" && l.dtm.as_ref().map(|d| d.tris.is_empty()).unwrap_or(true) {
                        bad.push(format!("{}: no triangles", p.display()));
                    }
                }
                Err(e) => bad.push(e),
            }
        }
    }
    println!("demo files opened: {}, triangles: {}, problems: {}", ok, tris, bad.len());
    for b in bad.iter().take(20) {
        println!("  {}", b);
    }
    assert!(ok > 300);
    assert!(bad.len() * 20 < ok, "too many demo files failed: {:?}", &bad[..bad.len().min(10)]);
}

/// The person's large survey data (run with: cargo test --release -- --ignored --nocapture).
#[test]
#[ignore]
fn big_demo_update_loads_fast() {
    let dir = std::path::Path::new("../demo_data/demo update");
    if !dir.is_dir() {
        return;
    }
    for name in ["2026_11_21_update_topo_progres_tofu_sma_original_rev15_imam_.dtm", "2026_11_25_update_topo_progres_tofu_sma.dtm", "2026_11_25_update_topo_progres_tofu_sma_bdy.str"] {
        let t = std::time::Instant::now();
        let l = load_layer(&dir.join(name)).unwrap();
        println!(
            "{}: {} segments, {} points, {} triangles in {:.2} s",
            name,
            l.segments.len(),
            l.point_count(),
            l.dtm.as_ref().map(|d| d.tris.len()).unwrap_or(0),
            t.elapsed().as_secs_f64()
        );
    }
}

/// Cut and fill of the person's survey against the original's report
/// (run with: cargo test --release -- --ignored --nocapture).
#[test]
#[ignore]
fn big_demo_cut_fill_matches_report() {
    let dir = std::path::Path::new("../demo_data/demo update");
    if !dir.is_dir() {
        return;
    }
    let a = load_layer(&dir.join("2026_11_21_update_topo_progres_tofu_sma_original_rev15_imam_.dtm")).unwrap();
    let b = load_layer(&dir.join("2026_11_25_update_topo_progres_tofu_sma.dtm")).unwrap();
    let bdy = load_layer(&dir.join("2026_11_25_update_topo_progres_tofu_sma_bdy.str")).unwrap();
    let segs: Vec<&Segment> = bdy.segments.iter().filter(|s| s.string == 1).collect();
    let t = std::time::Instant::now();
    let r = crate::volume::cut_fill_boundary(a.dtm.as_ref().unwrap(), b.dtm.as_ref().unwrap(), &segs);
    println!("cut and fill in {:.2} s", t.elapsed().as_secs_f64());
    // the original's report (Nov 25, 2026)
    let report = [
        (122775.545, 13697.516, 910.749, 1036.682, 9.859),
        (5.238, 33.210, 106.850, 173.913, 0.000),
        (104741.490, 15363.317, 964.445, 1070.819, 0.046),
        (25400.696, 3853.208, 41.640, 90.933, 0.000),
        (387903.310, 33591.666, 386.493, 638.251, 0.000),
        (1756543.441, 204066.257, 5792.833, 8246.599, 1629.790),
        (37417.313, 9194.892, 115.940, 312.188, 0.031),
        (16748.842, 4867.872, 474.065, 1053.177, 660.686),
        (29231.309, 6452.453, 110.330, 296.825, 0.335),
        (6956.537, 2779.108, 396.440, 780.978, 0.000),
        (36618.757, 11769.389, 211.291, 435.587, 4.336),
        (3442109.317, 289946.948, 17224.160, 14326.429, 3972.346),
    ];
    let mut tot = (0.0, 0.0);
    for (i, v) in r.iter().enumerate() {
        let e = report.get(i).copied().unwrap_or_default();
        println!(
            "seg {:>2}: cut {:>14.3} ({:>14.3})  cut area {:>12.3} ({:>12.3})  fill {:>11.3} ({:>11.3})  fill area {:>11.3} ({:>11.3})  common {:>9.3} ({:>9.3})",
            i + 1, v.cut_vol, e.0, v.cut_area, e.1, v.fill_vol, e.2, v.fill_area, e.3, v.common_area, e.4
        );
        tot.0 += v.cut_vol;
        tot.1 += v.fill_vol;
    }
    println!("total cut {:.3} (5966451.795), fill {:.3} (26735.236)", tot.0, tot.1);
    assert_eq!(r.len(), 12);
    assert!((tot.0 - 5966451.795).abs() / 5966451.795 < 0.001, "cut {}", tot.0);
}

#[test]
fn breaklines_and_boundary() {
    let pit = crate::view::sample_pit();
    let r = create_dtm(&pit.segments, true, None).unwrap();
    assert!(r.dtm.tris.len() > 1000);
    assert!(r.breaklines_used > 1000);
    let r2 = create_dtm(&pit.segments, true, Some(12)).unwrap();
    assert!(r2.removed_outside > 0);
    assert!(r2.dtm.tris.len() > 1000, "clockwise boundary keeps the inside");
}
