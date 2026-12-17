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

/// 对本地坐标 path 做非均匀缩放（所有命令均为绝对坐标 x y 成对）。
pub(crate) fn scale_path(path: &str, sx: f64, sy: f64) -> String {
    if (sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9 {
        return path.to_string();
    }
    let mut out = Vec::new();
    let mut coord_index = 0usize;
    for token in path.split_whitespace() {
        let is_cmd = token
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic());
        if is_cmd {
            out.push(token.to_string());
            coord_index = 0;
            continue;
        }
        if let Ok(v) = token.parse::<f64>() {
            let factor = if coord_index.is_multiple_of(2) {
                sx
            } else {
                sy
            };
            out.push(n(v * factor));
            coord_index += 1;
        } else {
            out.push(token.to_string());
        }
    }
    out.join(" ")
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
        "ellipse" => {
            let cx = w / 2.0;
            let cy = h / 2.0;
            format!(
                "M {} 0 A {} {} 0 1 1 {} {} A {} {} 0 1 1 {} 0 Z",
                n(cx),
                n(cx),
                n(cy),
                n(cx),
                n(h),
                n(cx),
                n(cy),
                n(cx)
            )
        },
        "line" | "straightConnector1" => format!("M 0 0 L {} {}", n(w), n(h)),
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
    fn custom_geometry_with_arc_falls_back() {
        let xml = r#"<a:custGeom xmlns:a="urn:a"><a:pathLst><a:path><a:moveTo><a:pt x="0" y="0"/></a:moveTo><a:arcTo wR="10" hR="10" stAng="0" swAng="5400000"/></a:path></a:pathLst></a:custGeom>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        assert!(custom_geometry_path(doc.root_element(), 100.0, 100.0).is_none());
    }
}
