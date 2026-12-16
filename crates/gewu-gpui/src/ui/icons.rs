//! Small icons drawn directly in the current foreground color.
use gpui_kit::*;

#[derive(Clone, Copy)]
pub(crate) enum ChevronDirection {
    Down,
    Right,
}

pub(crate) fn chevron(direction: ChevronDirection, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let mut path = PathBuilder::stroke(px(1.3));
            let vertices = match direction {
                ChevronDirection::Down => [(-3., -1.5), (0., 1.5), (3., -1.5)],
                ChevronDirection::Right => [(-1.5, -3.), (1.5, 0.), (-1.5, 3.)],
            };
            let [a, b, c] = vertices.map(|(x, y)| center + point(px(x), px(y)));
            path.move_to(a);
            path.line_to(b);
            path.line_to(c);
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(12.))
    .flex_none()
}

pub(crate) fn sliders_icon(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let o = bounds.origin;
            for (y, knob_x) in [(3.5, 2.75), (8.375, 6.75)] {
                window.paint_quad(
                    fill(
                        Bounds::new(o + point(px(1.5), px(y)), size(px(10.), px(1.25))),
                        color,
                    )
                    .corner_radii(px(0.625)),
                );
                window.paint_quad(
                    fill(
                        Bounds::new(o + point(px(knob_x), px(y - 1.125)), size(px(3.5), px(3.5))),
                        color,
                    )
                    .corner_radii(px(1.75)),
                );
            }
        },
    )
    .size(px(13.))
    .flex_none()
}
