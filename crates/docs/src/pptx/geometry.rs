//! DrawingML 预设几何 → SVG path（本地坐标系 0..w × 0..h，单位 EMU）。
//! 未覆盖的预设返回 None，由调用方降级为矩形并记录 warning。

use std::collections::HashMap;

use super::xml::{self, XmlNode};

fn n(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn polygon(points: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        let cmd = if i == 0 { "M" } else { "L" };
        out.push_str(&format!(" {cmd} {} {}", n(*x), n(*y)));
    }
    out.push_str(" Z");
    out.trim_start().to_string()
}

fn regular_polygon(sides: usize, w: f64, h: f64) -> String {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;
    let mut pts = Vec::with_capacity(sides);
    for i in 0..sides {
        let angle =
            -std::f64::consts::FRAC_PI_2 + (i as f64) * std::f64::consts::TAU / (sides as f64);
        pts.push((cx + rx * angle.cos(), cy + ry * angle.sin()));
    }
    polygon(&pts)
}

fn star(points: usize, w: f64, h: f64) -> String {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;
    let mut pts = Vec::with_capacity(points * 2);
    for i in 0..points * 2 {
        let angle =
            -std::f64::consts::FRAC_PI_2 + (i as f64) * std::f64::consts::PI / (points as f64);
        let r = if i % 2 == 0 { 1.0 } else { 0.382 };
        pts.push((cx + rx * r * angle.cos(), cy + ry * r * angle.sin()));
    }
    polygon(&pts)
}

fn reflect_x(points: &[(f64, f64)], w: f64) -> Vec<(f64, f64)> {
    points.iter().map(|(x, y)| (w - *x, *y)).collect()
}

fn reflect_y(points: &[(f64, f64)], h: f64) -> Vec<(f64, f64)> {
    points.iter().map(|(x, y)| (*x, h - *y)).collect()
}

fn swap_xy(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    points.iter().map(|(x, y)| (*y, *x)).collect()
}

fn arrow_points(w: f64, h: f64, adj: &HashMap<String, f64>) -> Vec<(f64, f64)> {
    let adj1 = adj.get("adj1").copied().unwrap_or(50_000.0) / 100_000.0;
    let adj2 = adj.get("adj2").copied().unwrap_or(50_000.0) / 100_000.0;
    let shaft_half = (h * 0.5 * adj1).clamp(0.0, h / 2.0);
    let head = (w.min(h) * adj2).clamp(0.0, w);
    vec![
        (0.0, h / 2.0 - shaft_half),
        (w - head, h / 2.0 - shaft_half),
        (w - head, 0.0),
        (w, h / 2.0),
        (w - head, h),
        (w - head, h / 2.0 + shaft_half),
        (0.0, h / 2.0 + shaft_half),
    ]
}

pub(crate) fn rect_path(w: f64, h: f64) -> String {
    polygon(&[
        (0.0, 0.0),
        (w.max(0.0), 0.0),
        (w.max(0.0), h.max(0.0)),
        (0.0, h.max(0.0)),
    ])
}

/// 对本地坐标 path 做非均匀缩放。
///
/// 按 SVG path 命令语义区分坐标参数：`A` 命令的旋转角与大小弧/扫掠方向标志
/// 必须原样保留，否则缩放后的 flag 不再是 0/1，整个子路径会被浏览器丢弃。
pub(crate) fn scale_path(path: &str, sx: f64, sy: f64) -> String {
    if (sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9 {
        return path.to_string();
    }
    let mut out = Vec::new();
    let mut command: Option<char> = None;
    let mut param_index = 0usize;
    for token in path.split_whitespace() {
        let is_command = token.len() == 1
            && token
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic());
        if is_command {
            command = token.chars().next();
            param_index = 0;
            out.push(token.to_string());
            continue;
        }
        let Ok(v) = token.parse::<f64>() else {
            out.push(token.to_string());
            continue;
        };
        let scaled = match command {
            Some('M' | 'm' | 'L' | 'l' | 'T' | 't' | 'Q' | 'q' | 'S' | 's' | 'C' | 'c') => {
                if param_index.is_multiple_of(2) {
                    v * sx
                } else {
                    v * sy
                }
            },
            Some('H' | 'h') => v * sx,
            Some('V' | 'v') => v * sy,
            Some('A' | 'a') => match param_index % 7 {
                0 => v * sx,
                1 => v * sy,
                2..=4 => v,
                5 => v * sx,
                6 => v * sy,
                _ => v,
            },
            _ => v,
        };
        out.push(n(scaled));
        param_index += 1;
    }
    out.join(" ")
}

fn normalize_angle(deg: f64) -> f64 {
    if !deg.is_finite() {
        return 0.0;
    }
    let v = deg % 360.0;
    if v < 0.0 { v + 360.0 } else { v }
}

fn arc_point(cx: f64, cy: f64, rx: f64, ry: f64, deg: f64) -> (f64, f64) {
    let rad = deg.to_radians();
    (cx + rx * rad.cos(), cy + ry * rad.sin())
}

fn ellipse_arcs(cx: f64, cy: f64, rx: f64, ry: f64, clockwise: bool) -> String {
    let sweep = u8::from(clockwise);
    format!(
        "M {} {} A {} {} 0 1 {} {} {} A {} {} 0 1 {} {} {} Z",
        n(cx),
        n(cy - ry),
        n(rx),
        n(ry),
        sweep,
        n(cx),
        n(cy + ry),
        n(rx),
        n(ry),
        sweep,
        n(cx),
        n(cy - ry)
    )
}

fn arc_path(w: f64, h: f64, start_deg: f64, end_deg: f64) -> String {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let rx = w / 2.0;
    let ry = h / 2.0;
    let start = normalize_angle(start_deg);
    let mut sweep = normalize_angle(end_deg - start);
    if sweep <= 1e-9 {
        sweep = 360.0;
    }
    let (sx, sy) = arc_point(cx, cy, rx, ry, start);
    if sweep >= 359.999 {
        let (mx, my) = arc_point(cx, cy, rx, ry, start + 180.0);
        return format!(
            "M {} {} A {} {} 0 1 1 {} {} A {} {} 0 1 1 {} {}",
            n(sx),
            n(sy),
            n(rx),
            n(ry),
            n(mx),
            n(my),
            n(rx),
            n(ry),
            n(sx),
            n(sy)
        );
    }
    let (ex, ey) = arc_point(cx, cy, rx, ry, start + sweep);
    let large_arc = u8::from(sweep > 180.0);
    format!(
        "M {} {} A {} {} 0 {} 1 {} {}",
        n(sx),
        n(sy),
        n(rx),
        n(ry),
        large_arc,
        n(ex),
        n(ey)
    )
}

/// 常见预设几何的 SVG path；`adj` 为 `a:avLst/a:gd` 解析出的调整值（1/100000 单位）。
pub(crate) fn preset_path(
    preset: &str,
    w: f64,
    h: f64,
    adj: &HashMap<String, f64>,
) -> Option<String> {
    let w = w.max(0.0);
    let h = h.max(0.0);
    let adj_of = |name: &str, default: f64| adj.get(name).copied().unwrap_or(default) / 100_000.0;

    let path = match preset {
        "rect" | "flowChartProcess" => polygon(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]),
        "roundRect" | "flowChartAlternateProcess" | "flowChartTerminator" => {
            let r = (w.min(h) * adj_of("adj", 16_667.0)).clamp(0.0, w.min(h) / 2.0);
            if r < 0.01 {
                polygon(&[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])
            } else {
                [
                    format!("M {} 0", n(r)),
                    format!("L {} 0", n(w - r)),
                    format!("Q {} 0 {} {}", n(w), n(w), n(r)),
                    format!("L {} {}", n(w), n(h - r)),
                    format!("Q {} {} {} {}", n(w), n(h), n(w - r), n(h)),
                    format!("L {} {}", n(r), n(h)),
                    format!("Q 0 {} 0 {}", n(h), n(h - r)),
                    format!("L 0 {}", n(r)),
                    format!("Q 0 0 {} 0", n(r)),
                    "Z".to_string(),
                ]
                .join(" ")
            }
        },
        "ellipse" => ellipse_arcs(w / 2.0, h / 2.0, w / 2.0, h / 2.0, true),
        "line" | "straightConnector1" => format!("M 0 0 L {} {}", n(w), n(h)),
        "arc" => {
            let start_deg = adj.get("adj1").copied().unwrap_or(16_200_000.0) / 60_000.0;
            let end_deg = adj.get("adj2").copied().unwrap_or(0.0) / 60_000.0;
            arc_path(w, h, start_deg, end_deg)
        },
        "pie" => {
            let start_deg = adj.get("adj1").copied().unwrap_or(0.0) / 60_000.0;
            let end_deg = adj.get("adj2").copied().unwrap_or(16_200_000.0) / 60_000.0;
            let cx = w / 2.0;
            let cy = h / 2.0;
            let rx = w / 2.0;
            let ry = h / 2.0;
            let start = normalize_angle(start_deg);
            let mut sweep = normalize_angle(end_deg - start);
            if sweep <= 1e-9 {
                sweep = 360.0;
            }
            if sweep >= 359.999 {
                ellipse_arcs(cx, cy, rx, ry, true)
            } else {
                let (sx, sy) = arc_point(cx, cy, rx, ry, start);
                let (ex, ey) = arc_point(cx, cy, rx, ry, start + sweep);
                let large_arc = u8::from(sweep > 180.0);
                format!(
                    "M {} {} L {} {} A {} {} 0 {} 1 {} {} Z",
                    n(cx),
                    n(cy),
                    n(sx),
                    n(sy),
                    n(rx),
                    n(ry),
                    large_arc,
                    n(ex),
                    n(ey)
                )
            }
        },
        "donut" => {
            let adj = adj
                .get("adj")
                .copied()
                .unwrap_or(25_000.0)
                .clamp(0.0, 50_000.0);
            let cx = w / 2.0;
            let cy = h / 2.0;
            let rx = w / 2.0;
            let ry = h / 2.0;
            let thickness = w.min(h) * adj / 100_000.0;
            let irx = (rx - thickness).max(0.0);
            let iry = (ry - thickness).max(0.0);
            let outer = ellipse_arcs(cx, cy, rx, ry, true);
            if irx <= 1e-6 || iry <= 1e-6 {
                outer
            } else {
                let inner = ellipse_arcs(cx, cy, irx, iry, false);
                format!("{outer} {inner}")
            }
        },
        "triangle" | "flowChartExtract" => polygon(&[(w / 2.0, 0.0), (w, h), (0.0, h)]),
        "rtTriangle" => polygon(&[(0.0, 0.0), (w, h), (0.0, h)]),
        "diamond" | "flowChartDecision" => {
            polygon(&[(w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h), (0.0, h / 2.0)])
        },
        "parallelogram" | "flowChartInputOutput" => {
            let dx = (w.min(h) * adj_of("adj", 25_000.0)).min(w / 2.0);
            polygon(&[(dx, 0.0), (w, 0.0), (w - dx, h), (0.0, h)])
        },
        "trapezoid" => {
            let dx = (w.min(h) * adj_of("adj", 25_000.0)).min(w / 2.0);
            polygon(&[(dx, 0.0), (w - dx, 0.0), (w, h), (0.0, h)])
        },
        "pentagon" => regular_polygon(5, w, h),
        "hexagon" | "flowChartPreparation" => polygon(&[
            (w * 0.25, 0.0),
            (w * 0.75, 0.0),
            (w, h / 2.0),
            (w * 0.75, h),
            (w * 0.25, h),
            (0.0, h / 2.0),
        ]),
        "chevron" => {
            let dx = (w.min(h) * adj_of("adj", 50_000.0)).min(w / 2.0);
            polygon(&[
                (0.0, 0.0),
                (w - dx, 0.0),
                (w, h / 2.0),
                (w - dx, h),
                (0.0, h),
                (dx, h / 2.0),
            ])
        },
        "homePlate" => {
            let dx = (w.min(h) * adj_of("adj", 50_000.0)).min(w);
            polygon(&[
                (0.0, 0.0),
                (w - dx, 0.0),
                (w, h / 2.0),
                (w - dx, h),
                (0.0, h),
            ])
        },
        "plus" => {
            let cx = w / 2.0;
            let cy = h / 2.0;
            let t = (w.min(h) * adj_of("adj", 25_000.0)).clamp(0.0, w.min(h) / 2.0);
            polygon(&[
                (cx - t, 0.0),
                (cx + t, 0.0),
                (cx + t, cy - t),
                (w, cy - t),
                (w, cy + t),
                (cx + t, cy + t),
                (cx + t, h),
                (cx - t, h),
                (cx - t, cy + t),
                (0.0, cy + t),
                (0.0, cy - t),
                (cx - t, cy - t),
            ])
        },
        "rightArrow" => polygon(&arrow_points(w, h, adj)),
        "leftArrow" => polygon(&reflect_x(&arrow_points(w, h, adj), w)),
        "upArrow" => polygon(&swap_xy(&arrow_points(h, w, adj))),
        "downArrow" => polygon(&reflect_y(&swap_xy(&arrow_points(h, w, adj)), h)),
        "star5" => star(5, w, h),
        "star4" => star(4, w, h),
        _ => return None,
    };
    Some(path)
}

fn path_points(node: XmlNode<'_, '_>, sx: f64, sy: f64) -> Option<Vec<(f64, f64)>> {
    let mut pts = Vec::new();
    for pt in xml::children(node, "pt") {
        let x = xml::attr_f64(pt, "x")? * sx;
        let y = xml::attr_f64(pt, "y")? * sy;
        pts.push((x, y));
    }
    Some(pts)
}

/// `a:custGeom` → SVG path。仅支持 moveTo/lnTo/cubicBezTo/quadBezTo/close；
/// 含 arcTo 等未支持指令时返回 None（调用方降级为矩形）。
pub(crate) fn custom_geometry_path(cust_geom: XmlNode<'_, '_>, w: f64, h: f64) -> Option<String> {
    let path_lst = xml::child(cust_geom, "pathLst")?;
    let mut out = String::new();
    for path in xml::children(path_lst, "path") {
        let pw = xml::attr_f64(path, "w").unwrap_or(w);
        let ph = xml::attr_f64(path, "h").unwrap_or(h);
        let sx = if pw.abs() > f64::EPSILON { w / pw } else { 1.0 };
        let sy = if ph.abs() > f64::EPSILON { h / ph } else { 1.0 };
        for cmd in path.children().filter(|c| c.is_element()) {
            match cmd.tag_name().name() {
                "moveTo" => {
                    let pts = path_points(cmd, sx, sy)?;
                    let (first, rest) = pts.split_first()?;
                    out.push_str(&format!(" M {} {}", n(first.0), n(first.1)));
                    for (x, y) in rest {
                        out.push_str(&format!(" L {} {}", n(*x), n(*y)));
                    }
                },
                "lnTo" => {
                    for (x, y) in path_points(cmd, sx, sy)? {
                        out.push_str(&format!(" L {} {}", n(x), n(y)));
                    }
                },
                "cubicBezTo" => {
                    let pts = path_points(cmd, sx, sy)?;
                    if pts.len() < 3 {
                        return None;
                    }
                    let (chunks, _) = pts.as_chunks::<3>();
                    for chunk in chunks {
                        out.push_str(&format!(
                            " C {} {} {} {} {} {}",
                            n(chunk[0].0),
                            n(chunk[0].1),
                            n(chunk[1].0),
                            n(chunk[1].1),
                            n(chunk[2].0),
                            n(chunk[2].1)
                        ));
                    }
                },
                "quadBezTo" => {
                    let pts = path_points(cmd, sx, sy)?;
                    if pts.len() < 2 {
                        return None;
                    }
                    let (chunks, _) = pts.as_chunks::<2>();
                    for chunk in chunks {
                        out.push_str(&format!(
                            " Q {} {} {} {}",
                            n(chunk[0].0),
                            n(chunk[0].1),
                            n(chunk[1].0),
                            n(chunk[1].1)
                        ));
                    }
                },
                "close" => out.push_str(" Z"),
                _ => return None,
            }
        }
    }
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_presets_produce_paths() {
        let adj = HashMap::new();
        for preset in [
            "rect",
            "roundRect",
            "ellipse",
            "line",
            "straightConnector1",
            "triangle",
            "rtTriangle",
            "diamond",
            "parallelogram",
            "trapezoid",
            "pentagon",
            "hexagon",
            "chevron",
            "homePlate",
            "plus",
            "rightArrow",
            "leftArrow",
            "upArrow",
            "downArrow",
            "star5",
        ] {
            let path = preset_path(preset, 1000.0, 500.0, &adj)
                .unwrap_or_else(|| panic!("missing preset path: {preset}"));
            assert!(path.starts_with('M'), "{preset}: {path}");
        }
        assert!(preset_path("unknownShape", 1000.0, 500.0, &adj).is_none());
    }

    #[test]
    fn round_rect_respects_adjustment() {
        let mut adj = HashMap::new();
        adj.insert("adj".to_string(), 0.0);
        let path = preset_path("roundRect", 100.0, 50.0, &adj).unwrap();
        assert!(path.starts_with("M 0 0"), "{path}");
    }

    #[test]
    fn custom_geometry_scales_points() {
        let xml = r#"<a:custGeom xmlns:a="urn:a"><a:pathLst><a:path w="100" h="50">
            <a:moveTo><a:pt x="0" y="0"/></a:moveTo>
            <a:lnTo><a:pt x="100" y="50"/></a:lnTo>
            <a:close/>
        </a:path></a:pathLst></a:custGeom>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        let path = custom_geometry_path(doc.root_element(), 200.0, 100.0).unwrap();
        assert!(path.contains("M 0 0"), "{path}");
        assert!(path.contains("L 200 100"), "{path}");
        assert!(path.ends_with('Z'), "{path}");
    }

    #[test]
    fn scales_path_coordinates() {
        let scaled = scale_path("M 0 0 L 100 50 Q 25 75 100 100 Z", 2.0, 0.5);
        assert_eq!(scaled, "M 0 0 L 200 25 Q 50 37.5 200 50 Z");
        assert_eq!(rect_path(10.0, 20.0), "M 0 0 L 10 0 L 10 20 L 0 20 Z");
    }

    #[test]
    fn arc_preset_respects_start_and_end_angles() {
        let mut adj = HashMap::new();
        adj.insert("adj1".to_string(), 0.0);
        adj.insert("adj2".to_string(), 5_400_000.0);
        let path = preset_path("arc", 200.0, 200.0, &adj).unwrap();
        assert_eq!(path, "M 200 100 A 100 100 0 0 1 100 200");
    }

    #[test]
    fn arc_preset_handles_large_sweep() {
        let mut adj = HashMap::new();
        adj.insert("adj1".to_string(), 0.0);
        adj.insert("adj2".to_string(), 12_600_000.0);
        let path = preset_path("arc", 200.0, 200.0, &adj).unwrap();
        assert!(path.starts_with("M 200 100 A 100 100 0 1 1"), "{path}");
    }

    #[test]
    fn pie_and_donut_presets_generate_expected_paths() {
        let mut adj = HashMap::new();
        adj.insert("adj1".to_string(), 0.0);
        adj.insert("adj2".to_string(), 5_400_000.0);
        assert_eq!(
            preset_path("pie", 200.0, 200.0, &adj).unwrap(),
            "M 100 100 L 200 100 A 100 100 0 0 1 100 200 Z"
        );

        let mut adj = HashMap::new();
        adj.insert("adj".to_string(), 25_000.0);
        let donut = preset_path("donut", 200.0, 200.0, &adj).unwrap();
        assert!(donut.contains("A 100 100 0 1 1"), "{donut}");
        assert!(donut.contains("M 100 50 A 50 50 0 1 0"), "{donut}");
    }

    #[test]
    fn scales_arc_path_without_corrupting_flags() {
        let scaled = scale_path("M 0 0 A 100 50 0 1 1 200 100 Z", 2.0, 0.5);
        assert_eq!(scaled, "M 0 0 A 200 25 0 1 1 400 50 Z");
    }

    #[test]
    fn custom_geometry_with_arc_falls_back() {
        let xml = r#"<a:custGeom xmlns:a="urn:a"><a:pathLst><a:path><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:arcTo wR="10" hR="10" stAng="0" swAng="5400000"/></a:path></a:pathLst></a:custGeom>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        assert!(custom_geometry_path(doc.root_element(), 100.0, 100.0).is_none());
    }
}
