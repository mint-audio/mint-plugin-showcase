//! What a painter needs: colours, soft light and simple shapes.

use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, RadialGradient, Rect, Shader,
    SpreadMode, Stroke, Transform,
};

/// A colour, each part from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const WHITE: Tint = hex(0xffffff);
pub const GOLD: Tint = hex(0xf2b632);

pub const fn hex(value: u32) -> Tint {
    Tint { r: ((value >> 16) & 255) as f32 / 255.0, g: ((value >> 8) & 255) as f32 / 255.0, b: (value & 255) as f32 / 255.0, a: 1.0 }
}

impl Tint {
    /// `#5a7fb0`, or a friendly green for something else.
    pub fn read(text: &str) -> Self {
        let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()));
        hex(digits.and_then(|digits| u32::from_str_radix(digits, 16).ok()).unwrap_or(0x4fae7b))
    }

    pub fn fade(self, a: f32) -> Self {
        Self { a: self.a * a, ..self }
    }

    pub fn mix(self, other: Self, part: f32) -> Self {
        let mix = |one: f32, two: f32| one + (two - one) * part;
        Self { r: mix(self.r, other.r), g: mix(self.g, other.g), b: mix(self.b, other.b), a: mix(self.a, other.a) }
    }

    pub fn light(self, part: f32) -> Self {
        self.mix(Self { a: self.a, ..WHITE }, part)
    }

    /// Towards a deep, slightly violet dark, as shadows outside are. Yellow would turn to mud there, so it goes to brown.
    pub fn dark(self, part: f32) -> Self {
        let warm = ((self.r.min(self.g * 1.6) - self.b) * 2.0 - 0.3).clamp(0.0, 1.0);
        self.mix(Self { a: self.a, ..hex(0x1b1633).mix(hex(0x8a3f0c), warm) }, part)
    }

    fn hsl(self) -> (f32, f32, f32) {
        let (high, low) = (self.r.max(self.g).max(self.b), self.r.min(self.g).min(self.b));
        let (light, span) = ((high + low) / 2.0, high - low);
        if span < 1e-4 {
            return (0.0, 0.0, light);
        }
        let hue = if high == self.r {
            (self.g - self.b) / span
        } else if high == self.g {
            (self.b - self.r) / span + 2.0
        } else {
            (self.r - self.g) / span + 4.0
        };
        ((hue / 6.0).rem_euclid(1.0), span / (1.0 - (2.0 * light - 1.0).abs()).max(1e-4), light)
    }

    fn from_hsl(hue: f32, saturation: f32, light: f32) -> Self {
        let part = |shift: f32| {
            let at = (shift + hue * 12.0).rem_euclid(12.0);
            light - saturation * light.min(1.0 - light) * (at - 3.0).min(9.0 - at).clamp(-1.0, 1.0)
        };
        Self { r: part(0.0), g: part(8.0), b: part(4.0), a: 1.0 }
    }

    /// The same hue, as a petal would have it: covers are often too dark, too pale or grey.
    pub fn petal(self) -> Self {
        let (hue, saturation, light) = self.hsl();
        if saturation < 0.12 {
            return hex(0xf3ead6);
        }
        Self::from_hsl(hue, saturation.clamp(0.55, 0.88), light.clamp(0.52, 0.66))
    }

    /// The colour next to it on the wheel, for a second tone.
    pub fn turn(self, part: f32) -> Self {
        let (hue, saturation, light) = self.hsl();
        Self::from_hsl((hue + part).rem_euclid(1.0), saturation, light)
    }

    /// As in sleep: less colour, a little darker.
    pub fn asleep(self) -> Self {
        let grey = self.r * 0.3 + self.g * 0.59 + self.b * 0.11;
        self.mix(Tint { r: grey, g: grey * 0.97, b: grey * 0.9, a: self.a }, 0.6).dark(0.12)
    }

    fn color(self) -> Color {
        let part = |value: f32| value.clamp(0.0, 1.0);
        Color::from_rgba(part(self.r), part(self.g), part(self.b), part(self.a)).unwrap_or(Color::BLACK)
    }
}

/// Numbers that look random and are the same every time.
#[derive(Clone)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }

    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    /// From 0 up to 1.
    pub fn part(&mut self) -> f32 {
        (self.roll() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.part()
    }
}

#[derive(Clone)]
pub enum Fill {
    Flat(Tint),
    /// From one point to another.
    Line([f32; 2], [f32; 2], Vec<(f32, Tint)>),
    /// From the middle outwards.
    Round([f32; 2], f32, Vec<(f32, Tint)>),
}

impl From<Tint> for Fill {
    fn from(tint: Tint) -> Self {
        Self::Flat(tint)
    }
}

pub fn line(from: [f32; 2], to: [f32; 2], one: Tint, two: Tint) -> Fill {
    Fill::Line(from, to, vec![(0.0, one), (1.0, two)])
}

fn shader(fill: &Fill) -> Shader<'static> {
    let stops = |list: &[(f32, Tint)]| list.iter().map(|(at, tint)| GradientStop::new(*at, tint.color())).collect::<Vec<_>>();
    let point = |at: &[f32; 2]| Point::from_xy(at[0], at[1]);
    let first = |list: &[(f32, Tint)]| Shader::SolidColor(list.first().map_or(Color::TRANSPARENT, |(_, tint)| tint.color()));
    match fill {
        Fill::Flat(tint) => Shader::SolidColor(tint.color()),
        Fill::Line(from, to, list) => {
            LinearGradient::new(point(from), point(to), stops(list), SpreadMode::Pad, Transform::identity()).unwrap_or_else(|| first(list))
        }
        Fill::Round(middle, radius, list) => {
            RadialGradient::new(point(middle), point(middle), *radius, stops(list), SpreadMode::Pad, Transform::identity()).unwrap_or_else(|| first(list))
        }
    }
}

pub struct Canvas {
    pub map: Pixmap,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Self { map: Pixmap::new(width, height).expect("a size above zero") }
    }

    pub fn size(&self) -> (f32, f32) {
        (self.map.width() as f32, self.map.height() as f32)
    }

    pub fn fill(&mut self, path: &Path, fill: impl Into<Fill>, at: Transform) {
        let paint = Paint { shader: shader(&fill.into()), anti_alias: true, ..Paint::default() };
        self.map.fill_path(path, &paint, FillRule::Winding, at, None);
    }

    pub fn stroke(&mut self, path: &Path, tint: Tint, width: f32, at: Transform) {
        let paint = Paint { shader: Shader::SolidColor(tint.color()), anti_alias: true, ..Paint::default() };
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        self.map.stroke_path(path, &paint, &stroke, at, None);
    }

    pub fn ellipse(&mut self, x: f32, y: f32, rx: f32, ry: f32, fill: impl Into<Fill>, at: Transform) {
        if let Some(path) = oval(x, y, rx, ry) {
            self.fill(&path, fill, at);
        }
    }

    /// Light or shadow without an edge.
    pub fn glow(&mut self, x: f32, y: f32, rx: f32, ry: f32, tint: Tint, at: Transform) {
        let clear = tint.fade(0.0);
        let round = Fill::Round([0.0, 0.0], 1.0, vec![(0.0, tint), (0.35, tint.fade(0.62)), (0.7, tint.fade(0.16)), (1.0, clear)]);
        self.ellipse(0.0, 0.0, 1.0, 1.0, round, at.pre_translate(x, y).pre_scale(rx, ry));
    }

    /// Over everything that is there, as when the light changes.
    pub fn wash(&mut self, fill: impl Into<Fill>, how: BlendMode) {
        let (width, height) = self.size();
        let paint = Paint { shader: shader(&fill.into()), blend_mode: how, ..Paint::default() };
        if let Some(all) = Rect::from_xywh(0.0, 0.0, width, height) {
            self.map.fill_rect(all, &paint, Transform::identity(), None);
        }
    }
}

pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Option<Path> {
    PathBuilder::from_oval(Rect::from_ltrb(x - rx, y - ry, x + rx, y + ry)?)
}

/// A path from what a pen does: `M` move, `L` line, `Q` one handle, `C` two handles, `Z` close.
pub fn path(draw: impl FnOnce(&mut PathBuilder)) -> Path {
    let mut pen = PathBuilder::new();
    draw(&mut pen);
    // Only something without any extent makes none; a dot far outside takes its place.
    pen.finish().unwrap_or_else(|| oval(-1e4, -1e4, 1.0, 1.0).expect("a circle"))
}
