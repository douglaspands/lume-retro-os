//! The drawing boundary of the engine (lume-launcher D3). The screens draw rectangles,
//! textures and text through this trait and never see SDL, so the backend can change per
//! console (task 2.1) and the tests use [`FakeCanvas`].

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    /// `#rrggbb` or `#rrggbbaa`.
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.strip_prefix('#')?;
        let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
        match h.len() {
            6 => Some(Color { r: byte(0)?, g: byte(2)?, b: byte(4)?, a: 255 }),
            8 => Some(Color { r: byte(0)?, g: byte(2)?, b: byte(4)?, a: byte(6)? }),
            _ => None,
        }
    }

    pub fn opaque(self) -> Color {
        Color { a: 255, ..self }
    }

    /// `top` (with its alpha) laid over this color: what the screen shows there, opaque.
    pub fn under(self, top: Color) -> Color {
        let a = top.a as u32;
        let mix = |b: u8, t: u8| ((b as u32 * (255 - a) + t as u32 * a + 127) / 255) as u8;
        Color::rgb(mix(self.r, top.r), mix(self.g, top.g), mix(self.b, top.b))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn inset(&self, d: i32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2 * d).max(0), (self.h - 2 * d).max(0))
    }

    pub fn contains(&self, other: &Rect) -> bool {
        other.x >= self.x && other.y >= self.y && other.right() <= self.right() && other.bottom() <= self.bottom()
    }
}

/// A texture of the backend (thumbnail slot, glyph atlas).
pub type TextureId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub trait Canvas {
    fn size(&self) -> (i32, i32);
    fn clear(&mut self, c: Color);
    /// Rounded rectangle; `radius` 0 is square. Alpha below 255 blends.
    fn fill(&mut self, r: Rect, radius: i32, c: Color);
    /// A texture made from RGB565 pixels (thumbnails), owned by the backend.
    fn texture_rgb565(&mut self, w: u32, h: u32, pixels: &[u8]) -> Option<TextureId>;
    /// A mask texture (one alpha byte per pixel), drawn in one color by `draw_mask`: flat
    /// icons such as the console logos of a card theme, like the glyphs.
    fn texture_mask(&mut self, w: u32, h: u32, alpha: &[u8]) -> Option<TextureId>;
    /// A texture with its own colors and transparency (RGBA, 4 bytes per pixel, straight
    /// alpha), blended when drawn by `draw_texture`: the colored logos of a card theme.
    fn texture_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) -> Option<TextureId>;
    fn free_texture(&mut self, t: TextureId);
    /// The `src` part of a texture into `dst`.
    fn draw_texture(&mut self, t: TextureId, src: Rect, dst: Rect);
    /// A whole mask texture into `dst`, in the color `c`.
    fn draw_mask(&mut self, t: TextureId, dst: Rect, c: Color);
    /// One line of text with its left (or center, right) at `x` and its top at `y`, clipped
    /// to `max_w` (an ellipsis when it does not fit). Returns the drawn width.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, s: &str, x: i32, y: i32, px: f32, c: Color, align: Align, max_w: i32) -> i32;
    fn text_width(&mut self, s: &str, px: f32) -> i32;
    /// The same as `text` in the bold face (the regular one when there is no bold).
    #[allow(clippy::too_many_arguments)]
    fn text_bold(&mut self, s: &str, x: i32, y: i32, px: f32, c: Color, align: Align, max_w: i32) -> i32 {
        self.text(s, x, y, px, c, align, max_w)
    }
    fn text_width_bold(&mut self, s: &str, px: f32) -> i32 {
        self.text_width(s, px)
    }
    /// Limits drawing to `r` (None: the whole screen).
    fn set_clip(&mut self, r: Option<Rect>);
    /// The same as `text` in the medium face (500; the regular one when there is none).
    #[allow(clippy::too_many_arguments)]
    fn text_medium(&mut self, s: &str, x: i32, y: i32, px: f32, c: Color, align: Align, max_w: i32) -> i32 {
        self.text(s, x, y, px, c, align, max_w)
    }
    fn text_width_medium(&mut self, s: &str, px: f32) -> i32 {
        self.text_width(s, px)
    }
    fn present(&mut self);
}

/// The test backend: counts frames and records what was drawn, with no screen.
#[derive(Default)]
pub struct FakeCanvas {
    pub w: i32,
    pub h: i32,
    pub frames: u32,
    pub textures: u32,
    pub live_textures: i64,
    /// Texts of the last frame with their box (x, y, w)
    pub texts: Vec<(String, Rect)>,
    pub fills: Vec<(Rect, Color)>,
    /// Texts of the last frame that did not fit their room (drawn with an ellipsis)
    pub clipped: Vec<String>,
    /// The color of each text of the last frame, in the order of `texts`
    pub text_colors: Vec<Color>,
    /// The textures of the last frame: the part of the texture used and the box on screen
    pub pictures: Vec<(Rect, Rect)>,
    current_pictures: Vec<(Rect, Rect)>,
    current_clipped: Vec<String>,
    current_text_colors: Vec<Color>,
    current_texts: Vec<(String, Rect)>,
    current_fills: Vec<(Rect, Color)>,
    font: Option<crate::font::Font>,
    clip: Option<Rect>,
}

/// The part of `r` inside `clip` (None when nothing is left).
fn clip_to(r: Rect, clip: Option<Rect>) -> Option<Rect> {
    let Some(c) = clip else { return Some(r) };
    let (x0, y0) = (r.x.max(c.x), r.y.max(c.y));
    let (x1, y1) = (r.right().min(c.right()), r.bottom().min(c.bottom()));
    (x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
}

impl FakeCanvas {
    pub fn new(w: i32, h: i32) -> FakeCanvas {
        FakeCanvas { w, h, font: crate::font::Font::bundled(), ..Default::default() }
    }

    pub fn has_text(&self, s: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == s)
    }

    /// The color of the text `s` in the last frame (the first one drawn).
    pub fn text_color(&self, s: &str) -> Option<Color> {
        self.texts.iter().position(|(t, _)| t == s).and_then(|i| self.text_colors.get(i).copied())
    }
}

impl Canvas for FakeCanvas {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    fn clear(&mut self, _c: Color) {
        self.current_texts.clear();
        self.current_text_colors.clear();
        self.current_fills.clear();
        self.current_clipped.clear();
        self.current_pictures.clear();
    }

    fn fill(&mut self, r: Rect, _radius: i32, c: Color) {
        if let Some(r) = clip_to(r, self.clip) {
            self.current_fills.push((r, c));
        }
    }

    fn set_clip(&mut self, r: Option<Rect>) {
        self.clip = r;
    }

    fn texture_rgb565(&mut self, _w: u32, _h: u32, _pixels: &[u8]) -> Option<TextureId> {
        self.textures += 1;
        self.live_textures += 1;
        Some(self.textures)
    }

    fn free_texture(&mut self, _t: TextureId) {
        self.live_textures -= 1;
    }

    fn texture_mask(&mut self, _w: u32, _h: u32, _alpha: &[u8]) -> Option<TextureId> {
        self.textures += 1;
        self.live_textures += 1;
        Some(self.textures)
    }

    fn texture_rgba(&mut self, _w: u32, _h: u32, _rgba: &[u8]) -> Option<TextureId> {
        self.textures += 1;
        self.live_textures += 1;
        Some(self.textures)
    }

    fn draw_texture(&mut self, _t: TextureId, src: Rect, dst: Rect) {
        self.current_pictures.push((src, dst));
        // recorded with the fills: the layout tests check that everything is on screen
        if let Some(dst) = clip_to(dst, self.clip) {
            self.current_fills.push((dst, Color::default()));
        }
    }

    fn draw_mask(&mut self, _t: TextureId, dst: Rect, c: Color) {
        // recorded with the fills, in its color
        if let Some(dst) = clip_to(dst, self.clip) {
            self.current_fills.push((dst, c));
        }
    }

    fn text(&mut self, s: &str, x: i32, y: i32, px: f32, c: Color, align: Align, max_w: i32) -> i32 {
        let full = self.text_width(s, px);
        let w = full.min(max_w);
        let left = match align {
            Align::Left => x,
            Align::Center => x - w / 2,
            Align::Right => x - w,
        };
        // a text wider than its room is recorded with its full width: the tests look for it
        self.current_texts.push((s.to_string(), Rect::new(left, y, full, px as i32)));
        self.current_text_colors.push(c);
        if full > max_w {
            self.current_clipped.push(s.to_string());
        }
        w
    }

    fn text_width(&mut self, s: &str, px: f32) -> i32 {
        match &mut self.font {
            Some(f) => f.width(s, px),
            None => (s.chars().count() as f32 * px * 0.55) as i32,
        }
    }

    fn present(&mut self) {
        self.frames += 1;
        self.texts = std::mem::take(&mut self.current_texts);
        self.text_colors = std::mem::take(&mut self.current_text_colors);
        self.fills = std::mem::take(&mut self.current_fills);
        self.clipped = std::mem::take(&mut self.current_clipped);
        self.pictures = std::mem::take(&mut self.current_pictures);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(Color::parse("#141218"), Some(Color::rgb(0x14, 0x12, 0x18)));
        assert_eq!(Color::parse("#000000a8").unwrap().a, 0xa8);
        assert_eq!(Color::parse("red"), None);
        assert_eq!(Color::parse("#12345"), None);
        // a layer over a color: opaque wins, transparent leaves it, half is the middle
        let bg = Color::rgb(200, 100, 0);
        assert_eq!(bg.under(Color::parse("#000000ff").unwrap()), Color::rgb(0, 0, 0));
        assert_eq!(bg.under(Color::parse("#00000000").unwrap()), bg);
        assert_eq!(bg.under(Color::parse("#00000080").unwrap()), Color::rgb(100, 50, 0));
    }

    #[test]
    fn rects() {
        let r = Rect::new(10, 10, 100, 50);
        assert!(r.contains(&Rect::new(10, 10, 100, 50)));
        assert!(!r.contains(&Rect::new(10, 10, 101, 50)));
        assert_eq!(r.inset(5), Rect::new(15, 15, 90, 40));
    }
}
