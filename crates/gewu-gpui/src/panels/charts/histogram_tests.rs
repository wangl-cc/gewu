use gewu_core::{AxisScale, Histogram};
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, test::TestWindowExt};

use crate::theme::{GewuPalette, VisualCues};

struct Distribution(Histogram);

impl Render for Distribution {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        super::histogram(&self.0, false, |i| i.to_string(), window, cx)
    }
}

#[test]
fn enhanced_contrast_outlines_nonempty_inspector_bars() {
    let snapshot = crate::panels::tests::dataset();
    let score = snapshot.dataset().column_infos()[1].id;
    let distribution = snapshot
        .analyses()
        .distribution_with_ranges(
            score,
            crate::panels::charts::DEFAULT_BINS,
            AxisScale::Linear,
        )
        .unwrap();
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let (_, ui) = app.add_window_view(|_, _| Distribution(distribution.histogram.clone()));
    for enhanced in [false, true] {
        ui.update(|window, cx| {
            cx.set_global(VisualCues::for_enhancement(enhanced));
            window.render_frame(cx);
            let color = GewuPalette::get(cx).chart_primary;
            let quads = window.painted_quads();
            let bar = quads
                .iter()
                .find(|q| q.background.as_solid() == Some(color) && q.bounds.size.height.0 > 0.)
                .expect("a nonempty inspector bar");
            let outlined = quads.iter().any(|q| {
                q.bounds == bar.bounds
                    && q.border_widths.left.0 > 0.
                    && q.border_color.a > 0.
                    && q.border_color != color
            });
            assert_eq!(outlined, enhanced);
        });
    }
}
