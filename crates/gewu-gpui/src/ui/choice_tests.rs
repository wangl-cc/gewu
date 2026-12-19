use super::column_labels;

#[test]
fn generated_labels_avoid_real_names_even_after_reordering() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("columns.csv");
    std::fs::write(
        &path,
        "Source row,Source row · column 1,Source row · column 1 (2)\n",
    )
    .unwrap();
    let columns = gewu_core::Dataset::open(path).unwrap().column_infos();
    let labels: Vec<_> = column_labels(columns.iter(), Some("Source row")).collect();
    let mut names = std::collections::HashSet::from(["Source row"]);
    for (_, label) in &labels {
        assert!(names.insert(label.as_ref()), "duplicate label {label}");
    }
    assert_eq!(labels[1].1.as_ref(), columns[1].name);
    assert_eq!(labels[2].1.as_ref(), columns[2].name);
    assert!(column_labels(columns.iter().rev(), Some("Source row")).eq(labels.into_iter().rev()));
}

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
