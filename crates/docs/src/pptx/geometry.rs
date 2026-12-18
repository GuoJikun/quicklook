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

const ANGLE_UNITS_PER_DEGREE: f64 = 60_000.0;
const FULL_TURN_UNITS: f64 = 21_600_000.0;

fn builtin_guides(w: f64, h: f64) -> HashMap<String, f64> {
    let ss = w.min(h);
    let cd4 = FULL_TURN_UNITS / 4.0;
    let cd8 = FULL_TURN_UNITS / 8.0;
    let mut guides = HashMap::with_capacity(48);
    let entries: [(&str, f64); 44] = [
        ("w", w),
        ("h", h),
        ("ss", ss),
        ("ls", w.max(h)),
        ("hc", w / 2.0),
        ("vc", h / 2.0),
        ("t", 0.0),
        ("l", 0.0),
        ("b", h),
        ("r", w),
        ("wd2", w / 2.0),
        ("wd3", w / 3.0),
        ("wd4", w / 4.0),
        ("wd5", w / 5.0),
        ("wd6", w / 6.0),
        ("wd8", w / 8.0),
        ("wd10", w / 10.0),
        ("wd12", w / 12.0),
        ("wd32", w / 32.0),
        ("hd2", h / 2.0),
        ("hd3", h / 3.0),
        ("hd4", h / 4.0),
        ("hd5", h / 5.0),
        ("hd6", h / 6.0),
        ("hd8", h / 8.0),
        ("hd10", h / 10.0),
        ("ssd2", ss / 2.0),
        ("ssd4", ss / 4.0),
        ("ssd6", ss / 6.0),
        ("ssd8", ss / 8.0),
        ("ssd16", ss / 16.0),
        ("ssd32", ss / 32.0),
        ("cd2", FULL_TURN_UNITS / 2.0),
        ("cd4", cd4),
        ("cd6", FULL_TURN_UNITS / 6.0),
        ("cd8", cd8),
        ("3cd4", 3.0 * cd4),
        ("3cd8", 3.0 * cd8),
        ("5cd8", 5.0 * cd8),
        ("7cd8", 7.0 * cd8),
        ("cd", FULL_TURN_UNITS),
        ("3cd2", FULL_TURN_UNITS * 3.0 / 2.0),
        ("cd3", FULL_TURN_UNITS / 3.0),
        ("5cd4", 5.0 * cd4),
    ];
    for (name, value) in entries {
        guides.insert(name.to_string(), value);
    }
    guides
}

fn resolve_token(token: &str, guides: &HashMap<String, f64>) -> Option<f64> {
    let token = token.trim();
    if let Ok(value) = token.parse::<f64>() {
        return value.is_finite().then_some(value);
    }
    guides.get(token).copied().filter(|v| v.is_finite())
}

fn eval_formula(fmla: &str, guides: &HashMap<String, f64>) -> Option<f64> {
    let parts: Vec<&str> = fmla.split_whitespace().collect();
    let op = *parts.first()?;
    let arg = |i: usize| -> Option<f64> { resolve_token(parts.get(i + 1)?, guides) };
    let div = |num: f64, den: f64| if den == 0.0 { 0.0 } else { num / den };
    let value = match op {
        "val" => arg(0)?,
        "*/" => div(arg(0)? * arg(1)?, arg(2)?),
        "+-" => arg(0)? + arg(1)? - arg(2)?,
        "+/" => div(arg(0)? + arg(1)?, arg(2)?),
        "?:" => {
            if arg(0)? > 0.0 {
                arg(1)?
            } else {
                arg(2)?
            }
        },
        "abs" => arg(0)?.abs(),
        "sqrt" => arg(0)?.sqrt(),
        "max" => arg(0)?.max(arg(1)?),
        "min" => arg(0)?.min(arg(1)?),
        "mod" => {
            let a = arg(0)?;
            let b = arg(1)?;
            let c = arg(2)?;
            (a * a + b * b + c * c).sqrt()
        },
        "pin" => {
            let lo = arg(0)?;
            let value = arg(1)?;
            let hi = arg(2)?;
            if value < lo {
                lo
            } else if value > hi {
                hi
            } else {
                value
            }
        },
        "sin" => arg(0)? * (arg(1)? / ANGLE_UNITS_PER_DEGREE).to_radians().sin(),
        "cos" => arg(0)? * (arg(1)? / ANGLE_UNITS_PER_DEGREE).to_radians().cos(),
        "tan" => arg(0)? * (arg(1)? / ANGLE_UNITS_PER_DEGREE).to_radians().tan(),
        "at2" => {
            let x = arg(0)?;
            let y = arg(1)?;
            y.atan2(x).to_degrees() * ANGLE_UNITS_PER_DEGREE
        },
        "cat2" => {
            let a = arg(0)?;
            let x = arg(1)?;
            let y = arg(2)?;
            a * y.atan2(x).cos()
        },
        "sat2" => {
            let a = arg(0)?;
            let x = arg(1)?;
            let y = arg(2)?;
            a * y.atan2(x).sin()
        },
        _ => return None,
    };
    value.is_finite().then_some(value)
}

fn eval_guide_list(
    parent: Option<XmlNode<'_, '_>>,
    guides: &mut HashMap<String, f64>,
) -> Option<()> {
    let Some(parent) = parent else {
        return Some(());
    };
    for gd in xml::children(parent, "gd") {
        let name = xml::attr(gd, "name")?;
        let fmla = xml::attr(gd, "fmla")?;
        let value = eval_formula(fmla, guides)?;
        guides.insert(name.to_string(), value);
    }
    Some(())
}

/// 把 DrawingML `arcTo` 转为 SVG `A` 命令：当前点位于椭圆上的 `stAng` 处。
fn push_arc_command(
    out: &mut String,
    current: &mut Option<(f64, f64)>,
    rx_raw: f64,
    ry_raw: f64,
    st_ang: f64,
    sw_ang: f64,
) -> Option<()> {
    let (x0, y0) = match *current {
        Some(point) => point,
        None => {
            out.push_str(" M 0 0");
            (0.0, 0.0)
        },
    };
    let rx = rx_raw.abs();
    let ry = ry_raw.abs();
    if rx <= 1e-9 && ry <= 1e-9 {
        return Some(());
    }
    let st_rad = (st_ang / ANGLE_UNITS_PER_DEGREE).to_radians();
    let sw_deg = sw_ang / ANGLE_UNITS_PER_DEGREE;
    if sw_deg.abs() < 1e-9 {
        return Some(());
    }
    let cx = x0 - rx * st_rad.cos();
    let cy = y0 - ry * st_rad.sin();
    let sweep_flag = u8::from(sw_deg > 0.0);
    if sw_deg.abs() >= 359.999 {
        let half_rad = st_rad
            + if sw_deg > 0.0 {
                std::f64::consts::PI
            } else {
                -std::f64::consts::PI
            };
        let mid_x = cx + rx * half_rad.cos();
        let mid_y = cy + ry * half_rad.sin();
        let end_rad = st_rad + sw_deg.to_radians();
        let end_x = cx + rx * end_rad.cos();
        let end_y = cy + ry * end_rad.sin();
        out.push_str(&format!(
            " A {} {} 0 1 {} {} {} A {} {} 0 1 {} {} {}",
            n(rx),
            n(ry),
            sweep_flag,
            n(mid_x),
            n(mid_y),
            n(rx),
            n(ry),
            sweep_flag,
            n(end_x),
            n(end_y)
        ));
        *current = Some((end_x, end_y));
        return Some(());
    }
    let end_rad = st_rad + sw_deg.to_radians();
    let end_x = cx + rx * end_rad.cos();
    let end_y = cy + ry * end_rad.sin();
    let large_arc = u8::from(sw_deg.abs() > 180.0);
    out.push_str(&format!(
        " A {} {} 0 {} {} {} {}",
        n(rx),
        n(ry),
        large_arc,
        sweep_flag,
        n(end_x),
        n(end_y)
    ));
    *current = Some((end_x, end_y));
    Some(())
}

fn eval_preset_data(data: &str, w: f64, h: f64, adj: &HashMap<String, f64>) -> Option<String> {
    let mut guides = builtin_guides(w, h);
    let mut out = String::new();
    for line in data.lines() {
        if let Some(rest) = line.strip_prefix("av:") {
            if rest.is_empty() {
                continue;
            }
            for pair in rest.split('|') {
                let (name, fmla) = pair.split_once('=')?;
                let value = match adj.get(name).copied() {
                    Some(value) => value,
                    None => eval_formula(fmla, &guides)?,
                };
                guides.insert(name.to_string(), value);
            }
        } else if let Some(rest) = line.strip_prefix("gd:") {
            if rest.is_empty() {
                continue;
            }
            for pair in rest.split('|') {
                let (name, fmla) = pair.split_once('=')?;
                let value = eval_formula(fmla, &guides)?;
                guides.insert(name.to_string(), value);
            }
        } else if let Some(rest) = line.strip_prefix("p:") {
            let mut parts = rest.splitn(3, ':');
            let pw_raw = parts.next()?;
            let ph_raw = parts.next()?;
            let commands = parts.next()?;
            let pw = if pw_raw.is_empty() {
                w
            } else {
                pw_raw.parse::<f64>().ok()?
            };
            let ph = if ph_raw.is_empty() {
                h
            } else {
                ph_raw.parse::<f64>().ok()?
            };
            let sx = if pw.abs() > f64::EPSILON { w / pw } else { 1.0 };
            let sy = if ph.abs() > f64::EPSILON { h / ph } else { 1.0 };
            let mut current: Option<(f64, f64)> = None;
            let mut start: Option<(f64, f64)> = None;
            for command in commands.split(';') {
                let mut tokens = command.split_whitespace();
                let op = tokens.next()?;
                let args: Vec<&str> = tokens.collect();
                let coord = |index: usize, scale: f64| -> Option<f64> {
                    let token = args.get(index)?;
                    Some(resolve_token(token, &guides)? * scale)
                };
                let angle = |index: usize| -> Option<f64> {
                    let token = args.get(index)?;
                    resolve_token(token, &guides)
                };
                match op {
                    "M" => {
                        let x = coord(0, sx)?;
                        let y = coord(1, sy)?;
                        out.push_str(&format!(" M {} {}", n(x), n(y)));
                        current = Some((x, y));
                        if start.is_none() {
                            start = Some((x, y));
                        }
                    },
                    "L" => {
                        let x = coord(0, sx)?;
                        let y = coord(1, sy)?;
                        out.push_str(&format!(" L {} {}", n(x), n(y)));
                        current = Some((x, y));
                    },
                    "A" => {
                        let rx = coord(0, sx)?;
                        let ry = coord(1, sy)?;
                        let st_ang = angle(2)?;
                        let sw_ang = angle(3)?;
                        push_arc_command(&mut out, &mut current, rx, ry, st_ang, sw_ang)?;
                    },
                    "Q" => {
                        let cx = coord(0, sx)?;
                        let cy = coord(1, sy)?;
                        let x = coord(2, sx)?;
                        let y = coord(3, sy)?;
                        out.push_str(&format!(" Q {} {} {} {}", n(cx), n(cy), n(x), n(y)));
                        current = Some((x, y));
                    },
                    "C" => {
                        let c1x = coord(0, sx)?;
                        let c1y = coord(1, sy)?;
                        let c2x = coord(2, sx)?;
                        let c2y = coord(3, sy)?;
                        let x = coord(4, sx)?;
                        let y = coord(5, sy)?;
                        out.push_str(&format!(
                            " C {} {} {} {} {} {}",
                            n(c1x),
                            n(c1y),
                            n(c2x),
                            n(c2y),
                            n(x),
                            n(y)
                        ));
                        current = Some((x, y));
                    },
                    "Z" => {
                        out.push_str(" Z");
                        current = start;
                    },
                    _ => return None,
                }
            }
        } else if !line.trim().is_empty() {
            return None;
        }
    }
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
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
        _ => {
            let data = super::geometry_presets::preset_data(preset)?;
            return eval_preset_data(data, w, h, adj);
        },
    };
    Some(path)
}

fn path_points(
    node: XmlNode<'_, '_>,
    guides: &HashMap<String, f64>,
    sx: f64,
    sy: f64,
) -> Option<Vec<(f64, f64)>> {
    let mut pts = Vec::new();
    for pt in xml::children(node, "pt") {
        let x = resolve_token(xml::attr(pt, "x")?, guides)? * sx;
        let y = resolve_token(xml::attr(pt, "y")?, guides)? * sy;
        pts.push((x, y));
    }
    Some(pts)
}

/// `a:custGeom` → SVG path。支持 `gdLst`/`avLst` 公式引导、guide 引用，
/// 以及 moveTo/lnTo/arcTo/cubicBezTo/quadBezTo/close。
pub(crate) fn custom_geometry_path(cust_geom: XmlNode<'_, '_>, w: f64, h: f64) -> Option<String> {
    let path_lst = xml::child(cust_geom, "pathLst")?;
    let mut guides = builtin_guides(w, h);
    eval_guide_list(xml::child(cust_geom, "avLst"), &mut guides)?;
    eval_guide_list(xml::child(cust_geom, "gdLst"), &mut guides)?;
    let mut out = String::new();
    for path in xml::children(path_lst, "path") {
        let pw = xml::attr_f64(path, "w").unwrap_or(w);
        let ph = xml::attr_f64(path, "h").unwrap_or(h);
        let sx = if pw.abs() > f64::EPSILON { w / pw } else { 1.0 };
        let sy = if ph.abs() > f64::EPSILON { h / ph } else { 1.0 };
        let mut current: Option<(f64, f64)> = None;
        let mut start: Option<(f64, f64)> = None;
        for cmd in path.children().filter(|c| c.is_element()) {
            match cmd.tag_name().name() {
                "moveTo" => {
                    let pts = path_points(cmd, &guides, sx, sy)?;
                    let (first, rest) = pts.split_first()?;
                    out.push_str(&format!(" M {} {}", n(first.0), n(first.1)));
                    current = Some(*first);
                    if start.is_none() {
                        start = Some(*first);
                    }
                    for (x, y) in rest {
                        out.push_str(&format!(" L {} {}", n(*x), n(*y)));
                        current = Some((*x, *y));
                    }
                },
                "lnTo" => {
                    for (x, y) in path_points(cmd, &guides, sx, sy)? {
                        out.push_str(&format!(" L {} {}", n(x), n(y)));
                        current = Some((x, y));
                    }
                },
                "arcTo" => {
                    let resolve_attr = |name: &str| -> Option<f64> {
                        resolve_token(xml::attr(cmd, name)?, &guides)
                    };
                    let rx = resolve_attr("wR")? * sx;
                    let ry = resolve_attr("hR")? * sy;
                    let st_ang = resolve_attr("stAng")?;
                    let sw_ang = resolve_attr("swAng")?;
                    push_arc_command(&mut out, &mut current, rx, ry, st_ang, sw_ang)?;
                },
                "cubicBezTo" => {
                    let pts = path_points(cmd, &guides, sx, sy)?;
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
                        current = Some((chunk[2].0, chunk[2].1));
                    }
                },
                "quadBezTo" => {
                    let pts = path_points(cmd, &guides, sx, sy)?;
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
                        current = Some((chunk[1].0, chunk[1].1));
                    }
                },
                "close" => {
                    out.push_str(" Z");
                    current = start;
                },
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
    fn custom_geometry_supports_arc_to_and_guides() {
        let xml = r#"<a:custGeom xmlns:a="urn:a">
            <a:avLst><a:gd name="adj" fmla="val 25000"/></a:avLst>
            <a:gdLst><a:gd name="r" fmla="*/ ss adj 100000"/></a:gdLst>
            <a:pathLst><a:path>
                <a:moveTo><a:pt x="0" y="r"/></a:moveTo>
                <a:arcTo wR="r" hR="r" stAng="10800000" swAng="5400000"/>
                <a:lnTo><a:pt x="r" y="r"/></a:lnTo>
                <a:close/>
            </a:path></a:pathLst>
        </a:custGeom>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        let path = custom_geometry_path(doc.root_element(), 200.0, 200.0).unwrap();
        assert_eq!(path, "M 0 50 A 50 50 0 0 1 50 0 L 50 50 Z", "{path}");
    }

    #[test]
    fn data_driven_presets_produce_paths() {
        let adj = HashMap::new();
        for preset in [
            "heart",
            "cloud",
            "wedgeRectCallout",
            "flowChartDocument",
            "bentConnector2",
            "leftRightArrow",
            "star6",
            "mathPlus",
            "actionButtonHome",
        ] {
            let path = preset_path(preset, 1000.0, 500.0, &adj)
                .unwrap_or_else(|| panic!("missing preset path: {preset}"));
            assert!(path.starts_with('M'), "{preset}: {path}");
        }
        let heart = preset_path("heart", 1000.0, 500.0, &adj).unwrap();
        assert!(heart.contains(" C "), "{heart}");
        let cloud = preset_path("cloud", 1000.0, 500.0, &adj).unwrap();
        assert!(cloud.contains(" A "), "{cloud}");
        let bent = preset_path("bentConnector2", 1000.0, 500.0, &adj).unwrap();
        assert_eq!(bent, "M 0 0 L 1000 0 L 1000 500", "{bent}");
    }

    #[test]
    fn all_data_driven_presets_evaluate() {
        let data = include_str!("geometry_presets.rs");
        let adj = HashMap::new();
        let mut count = 0usize;
        for line in data.lines() {
            let line = line.trim();
            let Some(name) = line
                .strip_suffix("\" => {")
                .and_then(|value| value.strip_prefix('"'))
            else {
                continue;
            };
            let path = preset_path(name, 1000.0, 600.0, &adj)
                .unwrap_or_else(|| panic!("preset did not evaluate: {name}"));
            assert!(path.starts_with('M'), "{name}: {path}");
            count += 1;
        }
        assert_eq!(count, 156);
    }
}
