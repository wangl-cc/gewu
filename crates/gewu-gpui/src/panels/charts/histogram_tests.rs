use gewu_core::{AxisScale, Histogram};
use gpui_kit::{Context, IntoElement, Render, TestAppContext, Window, px, test::TestWindowExt};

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
        .distribution(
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

#[test]
fn a_single_value_draws_a_narrow_bar_over_the_middle_of_the_plot() {
    let file = tempfile::Builder::new().suffix(".csv").tempfile().unwrap();
    std::fs::write(file.path(), "value\n5\n5\n").unwrap();
    let dataset = gewu_core::Dataset::open(file.path()).unwrap();
    let column = dataset.column_infos()[0].id;
    let view = gewu_app::AppliedView::new(std::sync::Arc::new(dataset));
    let distribution = view
        .analyses()
        .distribution(
            column,
            crate::panels::charts::DEFAULT_BINS,
            AxisScale::Linear,
        )
        .unwrap();
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let (_, ui) = app.add_window_view(|_, _| Distribution(distribution.histogram.clone()));
    ui.update(|window, cx| {
        window.render_frame(cx);
        let plot = window.find(("inspector-histogram-bin", 0usize)).bounds();
        assert_eq!(plot.size.width, window.viewport_size().width);
        let color = GewuPalette::get(cx).chart_primary;
        let scale = window.scale_factor();
        let quads = window.painted_quads();
        let bar = quads
            .iter()
            .find(|q| q.background.as_solid() == Some(color))
            .expect("a bar")
            .bounds;
        let (left, width) = (bar.origin.x.0 / scale, bar.size.width.0 / scale);
        assert!(width < 60., "the bar is {width} wide");
        assert!((px(left + width / 2.) - plot.center().x).abs() <= px(1.));
    });
}
