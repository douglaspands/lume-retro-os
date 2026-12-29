//! The name of a game that both cards have, with its card after it: "Name (SD2)" (second-card D6).
//! The name is cut to its room, the card never is. A game without a copy never comes here: its name
//! is drawn as it was before there were two cards.

use crate::canvas::{Align, Canvas, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Bold,
}

impl Weight {
    fn width(self, c: &mut dyn Canvas, s: &str, px: f32) -> i32 {
        match self {
            Weight::Regular => c.text_width(s, px),
            Weight::Medium => c.text_width_medium(s, px),
            Weight::Bold => c.text_width_bold(s, px),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(self, c: &mut dyn Canvas, s: &str, x: i32, y: i32, px: f32, col: Color, max_w: i32) -> i32 {
        match self {
            Weight::Regular => c.text(s, x, y, px, col, Align::Left, max_w),
            Weight::Medium => c.text_medium(s, x, y, px, col, Align::Left, max_w),
            Weight::Bold => c.text_bold(s, x, y, px, col, Align::Left, max_w),
        }
    }
}

/// How the two are drawn: the size, the colors of the name and of the card, and the room between
/// them in pixels.
pub struct Look {
    pub weight: Weight,
    pub px: f32,
    pub name: Color,
    pub mark: Color,
    pub gap: f32,
}

/// `name` and "(mark)" on one line from `x` (or centered on it), in `max_w` together. Returns the
/// width of both.
#[allow(clippy::too_many_arguments)]
pub fn draw(c: &mut dyn Canvas, look: &Look, name: &str, mark: &str, x: i32, y: i32, align: Align, max_w: i32) -> i32 {
    let suffix = format!("({mark})");
    let sw = look.weight.width(c, &suffix, look.px);
    let gap = look.gap.round() as i32;
    let room = (max_w - gap - sw).max(0);
    let nw = look.weight.width(c, name, look.px).min(room);
    let all = nw + gap + sw;
    let left = match align {
        Align::Left => x,
        Align::Center => x - all / 2,
        Align::Right => x - all,
    };
    look.weight.text(c, name, left, y, look.px, look.name, room);
    look.weight.text(c, &suffix, left + nw + gap, y, look.px, look.mark, sw + 1);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::FakeCanvas;

    #[test]
    fn the_name_is_cut_and_the_card_is_not() {
        let look = Look { weight: Weight::Medium, px: 20.0, name: Color::rgb(1, 1, 1), mark: Color::rgb(2, 2, 2), gap: 7.0 };
        let mut c = FakeCanvas::new(640, 480);
        let sw = c.text_width("(SD2)", 20.0);
        let long = "Game X ".repeat(20);
        for (name, align) in [("Game X", Align::Left), ("Game X", Align::Center), (long.as_str(), Align::Center), (long.as_str(), Align::Right)] {
            let x = match align {
                Align::Left => 20,
                Align::Center => 320,
                Align::Right => 620,
            };
            c.clear(Color::default());
            let all = draw(&mut c, &look, name, "SD2", x, 10, align, 600);
            c.present();
            let (n, s) = (c.texts[0].1, c.texts[1].1);
            assert_eq!(c.texts[1].0, "(SD2)");
            assert_eq!(c.clipped.iter().any(|t| t == name), name == long, "only the long name is cut");
            assert!(!c.clipped.iter().any(|t| t == "(SD2)"));
            assert_eq!(s.w, sw);
            assert!(n.x >= 20 && s.right() <= 620 && all <= 600, "{n:?} {s:?}");
            if name == long {
                assert_eq!((n.x, s.right()), (20, 620));
            } else {
                assert_eq!(s.x, n.right() + 7);
            }
            assert_eq!(c.text_colors, [look.name, look.mark]);
        }
    }
}
