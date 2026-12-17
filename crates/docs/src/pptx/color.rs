//! OOXML 颜色解析与变换（srgb/scheme/sys/prst/scrgb/hsl + tint/shade/lum/sat/alpha）。

use super::xml::{self, XmlNode};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Rgba {
    fn from_u8(rgb: [u8; 3]) -> Self {
        Self {
            r: f64::from(rgb[0]) / 255.0,
            g: f64::from(rgb[1]) / 255.0,
            b: f64::from(rgb[2]) / 255.0,
            a: 1.0,
        }
    }

    pub fn rgb_u8(&self) -> [u8; 3] {
        [
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    pub fn to_css(self) -> String {
        let rgb = self.rgb_u8();
        if self.a < 0.999 {
            let alpha = ((self.a.clamp(0.0, 1.0) * 1000.0).round() / 1000.0).to_string();
            format!("rgba({}, {}, {}, {})", rgb[0], rgb[1], rgb[2], alpha)
        } else {
            rgb_to_hex(rgb)
        }
    }
}

pub(crate) fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

#[derive(Debug, Clone)]
pub(crate) enum ColorBase {
    Fixed([u8; 3]),
    Scheme(String),
    PhClr,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ColorTransform {
    Alpha(f64),
    Tint(f64),
    Shade(f64),
    LumMod(f64),
    LumOff(f64),
    SatMod(f64),
    SatOff(f64),
}

#[derive(Debug, Clone)]
pub(crate) struct ColorTemplate {
    pub base: ColorBase,
    pub transforms: Vec<ColorTransform>,
}

fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let v = value.trim().trim_start_matches('#');
    if v.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&v[0..2], 16).ok()?;
    let g = u8::from_str_radix(&v[2..4], 16).ok()?;
    let b = u8::from_str_radix(&v[4..6], 16).ok()?;
    Some([r, g, b])
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// 解析颜色元素（`a:srgbClr` / `a:schemeClr` / `a:sysClr` / `a:prstClr` / `a:scrgbClr` / `a:hslClr`）。
pub(crate) fn parse_color_template(node: XmlNode<'_, '_>) -> Option<ColorTemplate> {
    let base = match node.tag_name().name() {
        "srgbClr" => ColorBase::Fixed(parse_hex(xml::attr(node, "val")?)?),
        "schemeClr" => {
            let val = xml::attr(node, "val")?;
            if val == "phClr" {
                ColorBase::PhClr
            } else {
                ColorBase::Scheme(val.to_string())
            }
        },
        "sysClr" => {
            if let Some(rgb) = xml::attr(node, "lastClr").and_then(parse_hex) {
                ColorBase::Fixed(rgb)
            } else {
                ColorBase::Fixed(sys_color(xml::attr(node, "val")?)?)
            }
        },
        "prstClr" => ColorBase::Fixed(preset_color(xml::attr(node, "val")?)?),
        "scrgbClr" => {
            // 线性 RGB 百分比（0..100%），近似转换到 sRGB
            let r = linear_to_srgb(xml::attr_pct(node, "r").unwrap_or(0.0));
            let g = linear_to_srgb(xml::attr_pct(node, "g").unwrap_or(0.0));
            let b = linear_to_srgb(xml::attr_pct(node, "b").unwrap_or(0.0));
            ColorBase::Fixed([
                (clamp01(r) * 255.0).round() as u8,
                (clamp01(g) * 255.0).round() as u8,
                (clamp01(b) * 255.0).round() as u8,
            ])
        },
        "hslClr" => {
            let hue = xml::attr_f64(node, "hue").unwrap_or(0.0) / 60_000.0;
            let sat = xml::attr_pct(node, "sat").unwrap_or(0.0);
            let lum = xml::attr_pct(node, "lum").unwrap_or(0.0);
            let (r, g, b) = hsl_to_rgb(hue, clamp01(sat), clamp01(lum));
            ColorBase::Fixed([
                (clamp01(r) * 255.0).round() as u8,
                (clamp01(g) * 255.0).round() as u8,
                (clamp01(b) * 255.0).round() as u8,
            ])
        },
        _ => return None,
    };

    let mut transforms = Vec::new();
    for child in node.children().filter(|c| c.is_element()) {
        let Some(frac) = xml::attr_pct(child, "val") else {
            continue;
        };
        let t = match child.tag_name().name() {
            "alpha" => ColorTransform::Alpha(clamp01(frac)),
            "tint" => ColorTransform::Tint(clamp01(frac)),
            "shade" => ColorTransform::Shade(clamp01(frac)),
            "lumMod" => ColorTransform::LumMod(frac),
            "lumOff" => ColorTransform::LumOff(frac),
            "satMod" => ColorTransform::SatMod(frac),
            "satOff" => ColorTransform::SatOff(frac),
            _ => continue,
        };
        transforms.push(t);
    }

    Some(ColorTemplate { base, transforms })
}

pub(crate) fn resolve_color_rgba(
    template: &ColorTemplate,
    scheme: &dyn Fn(&str) -> Option<[u8; 3]>,
    ph: Option<[u8; 3]>,
) -> Option<Rgba> {
    let mut c = match &template.base {
        ColorBase::Fixed(rgb) => Rgba::from_u8(*rgb),
        ColorBase::Scheme(name) => Rgba::from_u8(scheme(name)?),
        ColorBase::PhClr => Rgba::from_u8(ph.or_else(|| scheme("dk1")).unwrap_or([0, 0, 0])),
    };

    for t in &template.transforms {
        match *t {
            ColorTransform::Alpha(a) => c.a = clamp01(a),
            ColorTransform::Tint(v) => {
                c.r = clamp01(c.r * (1.0 - v) + v);
                c.g = clamp01(c.g * (1.0 - v) + v);
                c.b = clamp01(c.b * (1.0 - v) + v);
            },
            ColorTransform::Shade(v) => {
                c.r = clamp01(c.r * v);
                c.g = clamp01(c.g * v);
                c.b = clamp01(c.b * v);
            },
            ColorTransform::LumMod(v) => {
                let (h, s, l) = rgb_to_hsl(c.r, c.g, c.b);
                let (r, g, b) = hsl_to_rgb(h, s, clamp01(l * v));
                (c.r, c.g, c.b) = (r, g, b);
            },
            ColorTransform::LumOff(v) => {
                let (h, s, l) = rgb_to_hsl(c.r, c.g, c.b);
                let (r, g, b) = hsl_to_rgb(h, s, clamp01(l + v));
                (c.r, c.g, c.b) = (r, g, b);
            },
            ColorTransform::SatMod(v) => {
                let (h, s, l) = rgb_to_hsl(c.r, c.g, c.b);
                let (r, g, b) = hsl_to_rgb(h, clamp01(s * v), l);
                (c.r, c.g, c.b) = (r, g, b);
            },
            ColorTransform::SatOff(v) => {
                let (h, s, l) = rgb_to_hsl(c.r, c.g, c.b);
                let (r, g, b) = hsl_to_rgb(h, clamp01(s + v), l);
                (c.r, c.g, c.b) = (r, g, b);
            },
        }
    }
    Some(c)
}

pub(crate) fn resolve_color_css(
    template: &ColorTemplate,
    scheme: &dyn Fn(&str) -> Option<[u8; 3]>,
    ph: Option<[u8; 3]>,
) -> Option<String> {
    resolve_color_rgba(template, scheme, ph).map(|c| c.to_css())
}

fn linear_to_srgb(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub(crate) fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < f64::EPSILON {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if (max - g).abs() < f64::EPSILON {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h, s, l)
}

pub(crate) fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    if s <= f64::EPSILON {
        return (l, l, l);
    }
    let h = h.rem_euclid(360.0) / 360.0;
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue_to_rgb = |mut t: f64| -> f64 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (
        hue_to_rgb(h + 1.0 / 3.0),
        hue_to_rgb(h),
        hue_to_rgb(h - 1.0 / 3.0),
    )
}

fn sys_color(name: &str) -> Option<[u8; 3]> {
    Some(match name {
        "window" | "windowText" | "captionText" | "btnText" | "menuText" | "infoText"
        | "grayText" | "highlightText" | "windowFrame" => {
            if name == "window" {
                [255, 255, 255]
            } else if name == "grayText" {
                [109, 109, 109]
            } else {
                [0, 0, 0]
            }
        },
        "btnFace" | "menu" => [240, 240, 240],
        "highlight" => [0, 120, 215],
        "infoBk" => [255, 255, 225],
        _ => return None,
    })
}

fn preset_color(name: &str) -> Option<[u8; 3]> {
    Some(match name {
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "red" => [255, 0, 0],
        "green" => [0, 128, 0],
        "blue" => [0, 0, 255],
        "yellow" => [255, 255, 0],
        "cyan" | "aqua" => [0, 255, 255],
        "magenta" | "fuchsia" => [255, 0, 255],
        "gray" | "grey" => [128, 128, 128],
        "darkGray" | "darkGrey" => [169, 169, 169],
        "lightGray" | "lightGrey" => [211, 211, 211],
        "silver" => [192, 192, 192],
        "maroon" => [128, 0, 0],
        "olive" => [128, 128, 0],
        "lime" => [0, 255, 0],
        "teal" => [0, 128, 128],
        "navy" => [0, 0, 128],
        "purple" => [128, 0, 128],
        "orange" => [255, 165, 0],
        "brown" => [165, 42, 42],
        "pink" => [255, 192, 203],
        "gold" => [255, 215, 0],
        "darkBlue" => [0, 0, 139],
        "darkCyan" => [0, 139, 139],
        "darkGreen" => [0, 100, 0],
        "darkRed" => [139, 0, 0],
        "darkMagenta" => [139, 0, 139],
        "darkOrange" => [255, 140, 0],
        "darkViolet" => [148, 0, 211],
        "darkSlateGray" | "darkSlateGrey" => [47, 79, 79],
        "lightBlue" => [173, 216, 230],
        "lightGreen" => [144, 238, 144],
        "lightYellow" => [255, 255, 224],
        "steelBlue" => [70, 130, 180],
        "royalBlue" => [65, 105, 225],
        "indigo" => [75, 0, 130],
        "crimson" => [220, 20, 60],
        "coral" => [255, 127, 80],
        "tomato" => [255, 99, 71],
        "turquoise" => [64, 224, 208],
        "violet" => [238, 130, 238],
        "wheat" => [245, 222, 179],
        "beige" => [245, 245, 220],
        "ivory" => [255, 255, 240],
        "khaki" => [240, 230, 140],
        "tan" => [210, 180, 140],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve_css(
        xml: &str,
        scheme: &dyn Fn(&str) -> Option<[u8; 3]>,
        ph: Option<[u8; 3]>,
    ) -> Option<String> {
        let doc = roxmltree::Document::parse(xml).ok()?;
        let ct = parse_color_template(doc.root_element())?;
        resolve_color_css(&ct, scheme, ph)
    }

    #[test]
    fn parses_srgb_and_alpha() {
        let css = resolve_css("<a:srgbClr xmlns:a='x' val='4472C4'/>", &|_| None, None);
        assert_eq!(css.as_deref(), Some("#4472C4"));

        let css = resolve_css(
            "<a:srgbClr xmlns:a='x' val='FF0000'><a:alpha val='50000'/></a:srgbClr>",
            &|_| None,
            None,
        );
        assert_eq!(css.as_deref(), Some("rgba(255, 0, 0, 0.5)"));
    }

    #[test]
    fn resolves_scheme_and_ph_clr() {
        let css = resolve_css(
            "<a:schemeClr xmlns:a='x' val='accent1'/>",
            &|name| (name == "accent1").then_some([0x44, 0x72, 0xC4]),
            None,
        );
        assert_eq!(css.as_deref(), Some("#4472C4"));

        let css = resolve_css(
            "<a:schemeClr xmlns:a='x' val='phClr'><a:alpha val='25000'/></a:schemeClr>",
            &|_| None,
            Some([255, 255, 255]),
        );
        assert_eq!(css.as_deref(), Some("rgba(255, 255, 255, 0.25)"));
    }

    #[test]
    fn applies_tint_shade_and_lum() {
        // 50% tint toward white: 0 * 0.5 + 0.5 = 0.5 -> 128 (127.5 rounds to 128)
        let css = resolve_css(
            "<a:srgbClr xmlns:a='x' val='000000'><a:tint val='50000'/></a:srgbClr>",
            &|_| None,
            None,
        );
        assert_eq!(css.as_deref(), Some("#808080"));

        // 50% shade
        let css = resolve_css(
            "<a:srgbClr xmlns:a='x' val='FFFFFF'><a:shade val='50000'/></a:srgbClr>",
            &|_| None,
            None,
        );
        assert_eq!(css.as_deref(), Some("#808080"));

        // lumMod / lumOff darken black? Test a colored example against known HSL math.
        let (h, s, l) = rgb_to_hsl(0.5, 0.5, 0.5);
        assert!(h.abs() < 1e-9 && s.abs() < 1e-9 && (l - 0.5).abs() < 1e-9);
        let (r, g, b) = hsl_to_rgb(120.0, 1.0, 0.5);
        assert!((r - 0.0).abs() < 1e-6 && (g - 1.0).abs() < 1e-6 && (b - 0.0).abs() < 1e-6);
    }
}
