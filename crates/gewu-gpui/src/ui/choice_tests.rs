#[test]
fn a_retained_selector_uses_the_current_callback() {
    use gpui_kit::{test::TestWindowExt, *};

    use super::{Choice, ChoiceField, ChoiceStyle};

    #[derive(Default)]
    struct Picker {
        generation: usize,
        confirmed: Option<usize>,
    }
    impl Render for Picker {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let generation = self.generation;
            let choose = cx.listener(move |picker, _, _, _| picker.confirmed = Some(generation));
            ChoiceField {
                id: "picker".into(),
                label: "Pick",
                style: ChoiceStyle::Field,
                options: vec![Choice {
                    value: (),
                    label: "One".into(),
                }],
                selected: None,
                search_prompt: None,
            }
            .element(window, cx, choose)
        }
    }

    let app = TestAppContext::single();
    let (handle, picker) = crate::ui_fixture::open_window(&app, |cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| Picker::default())
        })
    });
    let mut ui = VisualTestContext::from_window(handle, &app);
    ui.update(|w, cx| w.click("picker", cx));
    ui.run_until_parked();
    ui.update(|w, cx| {
        picker.update(cx, |picker, cx| {
            picker.generation = 1;
            cx.notify();
        });
        w.render_frame(cx);
        w.click("One", cx);
    });
    ui.run_until_parked();
    ui.update(|_, cx| assert_eq!(picker.read(cx).confirmed, Some(1)));
}
