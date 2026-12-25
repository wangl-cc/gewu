//! Window decorations, initial focus and focus recovery. Documents own their content
//! and toolbar. Auxiliary windows host a view, independently of whether it is a singleton.
pub(crate) use Auxiliary::{Dialog, Panel, Utility};
use gpui_kit::*;

use crate::{theme::GewuPalette, ui::style::RoleStyles};

pub(crate) const DOCUMENT_BAR: Pixels = px(52.);
const PANEL_BAR: Pixels = px(40.);
const DIALOG_BAR: Pixels = px(28.);
const INSET: Pixels = px(16.);

pub(crate) struct WindowFrame {
    title: SharedString,
    pub(crate) focus: FocusHandle,
    _restore_focus: Subscription,
}

impl WindowFrame {
    pub(crate) fn new<V: 'static>(
        title: SharedString,
        window: &mut Window,
        cx: &mut Context<V>,
        fallback: fn(&V, &App) -> FocusHandle,
    ) -> Self {
        window.set_window_title(&title);
        super::follow_appearance(window, cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // Wait for deferred focus transfers before restoring a Tab starting point.
        let restore = cx.on_focus_lost(window, move |_, window, cx| {
            cx.defer_in(window, move |view, window, cx| {
                if window.focused(cx).is_none() {
                    window.focus(&fallback(view, cx), cx);
                }
            });
        });
        Self {
            title,
            focus,
            _restore_focus: restore,
        }
    }

    /// Leave room for the native buttons to the left of the document name.
    pub(crate) fn document_title(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        drag_area(window, cx)
            .id("document-title")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .justify_center()
            .pl(if window.is_fullscreen() {
                px(12.)
            } else {
                px(90.)
            })
            .child(
                div()
                    .truncate()
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .test_support()
    }
}

fn drag_area(window: &mut Window, cx: &mut App) -> Div {
    let pressed = window.use_state(cx, |_, _| false);
    div()
        .on_mouse_down(
            MouseButton::Left,
            window.listener_for(&pressed, |pressed, ev: &MouseDownEvent, w, _| {
                *pressed = ev.click_count == 1;
                if ev.click_count == 2 {
                    w.titlebar_double_click();
                }
            }),
        )
        .on_mouse_down_out(window.listener_for(&pressed, |pressed, _, _, _| *pressed = false))
        .on_mouse_move(
            window.listener_for(&pressed, |pressed, ev: &MouseMoveEvent, w, _| {
                if std::mem::take(pressed) && ev.pressed_button == Some(MouseButton::Left) {
                    w.start_window_move();
                }
            }),
        )
}

fn options(size: Size<Pixels>, integrated_bar: Option<Pixels>, cx: &mut App) -> WindowOptions {
    let mut options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size, cx)),
        app_id: (cx.platform_info().os == OperatingSystem::Linux).then(|| "cc.loongw.Gewu".into()),
        focus: true,
        ..WindowOptions::default()
    };
    if let Some(height) = integrated_bar {
        // GPUI positions the top-left corner of the 14 pt system buttons.
        options.titlebar = Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), (height - px(14.)) / 2.)),
        });
        options.app_owns_titlebar_drag = true;
    }
    options
}

pub(crate) fn document_options(cx: &mut App) -> WindowOptions {
    let bar = (cx.platform_info().os == OperatingSystem::Mac).then_some(DOCUMENT_BAR);
    options(size(px(1280.), px(800.)), bar, cx)
}

#[derive(Clone, Copy)]
pub(crate) enum Auxiliary {
    /// Keeps the system title bar, for windows told apart by their titles.
    Utility,
    /// Integrates the title bar on macOS. The content scrolls to the other window edges.
    Panel,
    /// Integrates the title bar on macOS and insets the content on every side.
    Dialog,
}

impl Auxiliary {
    fn integrated_bar(self, cx: &App) -> Option<Pixels> {
        match (self, cx.platform_info().os) {
            (Panel, OperatingSystem::Mac) => Some(PANEL_BAR),
            (Dialog, OperatingSystem::Mac) => Some(DIALOG_BAR),
            _ => None,
        }
    }

    /// The integrated drag area replaces the top inset on macOS.
    pub(crate) fn open(
        self,
        title: &str,
        width: f32,
        height: f32,
        content: AnyView,
        cx: &mut App,
    ) -> impl Future<Output = Result<AnyWindowHandle>> + use<> {
        let title: SharedString = title.to_owned().into();
        let bar = self.integrated_bar(cx);
        let size = size(px(width), px(height) + bar.map_or(px(0.), |h| h - INSET));
        let options = options(size, bar, cx);
        let opening = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| AuxiliaryView {
                frame: WindowFrame::new(title, window, cx, |this: &AuxiliaryView, _| {
                    this.frame.focus.clone()
                }),
                style: self,
                content,
            })
        });
        async move { opening.await.map(|(handle, _)| handle) }
    }
}

struct AuxiliaryView {
    frame: WindowFrame,
    style: Auxiliary,
    content: AnyView,
}

impl Render for AuxiliaryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = div().size_full().track_focus(&self.frame.focus);
        if let Utility = self.style {
            return view.child(self.content.clone());
        }
        let colors = GewuPalette::get(cx);
        let mut view = view
            .flex()
            .flex_col()
            .bg(colors.canvas)
            .text_color(colors.foreground)
            .text_body();
        if let Some(height) = self.style.integrated_bar(cx) {
            view = view.child(drag_area(window, cx).flex_none().h(height));
        } else {
            view = view.pt(INSET);
        }
        let mut content = div().flex_1().min_h_0();
        if let Dialog = self.style {
            content = content.px_5().pb(INSET);
        }
        view.child(content.child(self.content.clone()))
    }
}

// Key the window by the content type. GPUI Kit wraps every view in the same Root.
enum Singleton<V> {
    Opening(std::marker::PhantomData<V>),
    Open(AnyWindowHandle),
}
impl<V: 'static> Global for Singleton<V> {}

impl Auxiliary {
    pub(crate) fn show_singleton<V: Render>(
        self,
        title: &'static str,
        width: f32,
        height: f32,
        content: impl FnOnce(&mut App) -> Entity<V>,
        cx: &mut App,
        on_error: impl FnOnce(String, &mut App) + 'static,
    ) {
        match cx.try_global::<Singleton<V>>() {
            Some(Singleton::Opening(_)) => return,
            Some(Singleton::Open(handle)) if cx.windows().contains(handle) => {
                // A command sent by this very window cannot borrow it again.
                // Its presence in the window list is enough to establish identity.
                let _ = (*handle).update(cx, |_, window, _| window.activate_window());
                return;
            }
            _ => {}
        }
        cx.set_global(Singleton::<V>::Opening(std::marker::PhantomData));
        let opening = self.open(title, width, height, content(cx).into(), cx);
        cx.spawn(async move |cx| {
            let result = opening.await;
            cx.update(|cx| match result {
                Ok(handle) => cx.set_global(Singleton::<V>::Open(handle)),
                Err(error) => {
                    cx.remove_global::<Singleton<V>>();
                    on_error(error.to_string(), cx);
                }
            });
        })
        .detach();
    }
}
