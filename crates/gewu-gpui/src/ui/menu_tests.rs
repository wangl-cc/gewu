use gpui_kit::{AppContext, Modifiers, test::TestWindowExt};

#[test]
fn pressing_anywhere_in_a_menu_row_paints_the_full_row() {
    use std::{cell::Cell, rc::Rc};

    use gpui_kit::{
        MouseButton, MouseMoveEvent, TestAppContext, VisualTestContext, WindowOptions,
        component::menu::PopupMenu, point, px,
    };

    // Mount the production PopupMenu without the document's rounded clipping layer.
    // Fast's painted_quads() exposes the top-level scene only.
    let app = TestAppContext::single();
    let activations = Rc::new(Cell::new(0));
    let (handle, _) = crate::ui_fixture::open_window(&app, |cx| {
        gpui_kit::init(cx);
        let activations = activations.clone();
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let popup = PopupMenu::build(window, cx, |menu, _, _| {
                menu.max_w(px(194.)).item(
                    super::item("Sort Ascending", true, None)
                        .on_click(move |_, _, _| activations.set(activations.get() + 1)),
                )
            });
            cx.new(|_| TestMenu(popup))
        })
    });
    let mut ui = VisualTestContext::from_window(handle, &app);
    for (i, inset) in [2., 18.].into_iter().enumerate() {
        let bounds = ui.update(|window, cx| {
            window.render_frame(cx);
            window.within("popup-menu").find(0usize).bounds()
        });
        let press = point(bounds.left() + px(inset), bounds.center().y);
        ui.simulate_event(MouseMoveEvent {
            position: press,
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        ui.run_until_parked();
        ui.simulate_mouse_down(press, MouseButton::Left, Modifiers::default());
        ui.update(|window, cx| {
            window.render_frame(cx);
            let fill = crate::theme::GewuPalette::get(cx).menu_pressed;
            let row = bounds.scale(window.scale_factor());
            assert!(
                window
                    .painted_quads()
                    .iter()
                    .any(|q| q.bounds == row && q.background.as_solid() == Some(fill)),
                "press {inset}pt from the row's left edge"
            );
        });
        ui.simulate_mouse_up(press, MouseButton::Left, Modifiers::default());
        ui.run_until_parked();
        assert_eq!(activations.get(), i + 1);
    }
    app.quit();
}

struct TestMenu(gpui_kit::Entity<gpui_kit::component::menu::PopupMenu>);

impl gpui_kit::Render for TestMenu {
    fn render(
        &mut self,
        _: &mut gpui_kit::Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        super::sized(self.0.clone())
    }
}
