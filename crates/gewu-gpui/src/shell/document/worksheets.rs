//! Worksheet tabs follow the current import and keep their scroll position across loads.
use gpui_kit::{base::Tab, *};

use super::Document;
use crate::ui::{scrolling_tabs, segment};

pub(super) struct WorksheetTabs {
    document: WeakEntity<Document>,
    scroll: ScrollHandle,
    _changes: Subscription,
}

impl Document {
    pub(super) fn sync_worksheet_tabs(&mut self, cx: &mut Context<Self>) {
        if self.import.sheets().is_empty() {
            self.worksheet_tabs = None;
        } else if self.worksheet_tabs.is_none() {
            let document = cx.entity();
            self.worksheet_tabs = Some(cx.new(|cx: &mut Context<WorksheetTabs>| WorksheetTabs {
                document: document.downgrade(),
                scroll: ScrollHandle::new(),
                _changes: cx.observe(&document, |_, _, cx| cx.notify()),
            }));
        }
    }
}

impl Render for WorksheetTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut scroller = div()
            .id("worksheet-options")
            .flex()
            .min_w_0()
            .py_0p5()
            .test_support();
        if let Some(document) = self.document.upgrade() {
            let doc = document.read(cx);
            let mut segments = Vec::new();
            for (index, name) in doc.import.sheets().iter().enumerate() {
                let sheet = name.clone();
                let parent = self.document.clone();
                let scroll = self.scroll.clone();
                let active = doc.import.selection().sheet.as_ref() == Some(name);
                let tab = Tab::new(("sheet", index))
                    .selected(active)
                    .set_position(index + 1, doc.import.sheets().len())
                    .accessibility_label(name.clone())
                    .on_click(move |_, window, cx| {
                        scroll.scroll_to_item(index);
                        let _ = parent.update(cx, |doc, cx| {
                            doc.edit_import(
                                |import| import.sheet = Some(sheet.clone()),
                                window,
                                cx,
                            );
                        });
                    });
                segments.push(segment(tab, name.clone(), active, cx).flex_none().px_2());
            }
            let tabs = scrolling_tabs(
                "worksheet-tabs",
                "Worksheets",
                &self.scroll,
                |tabs| tabs.children(segments),
                window,
                cx,
            );
            scroller = scroller.child(tabs);
        }
        scroller
    }
}
