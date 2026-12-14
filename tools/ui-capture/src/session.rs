use std::{
    fs,
    io::BufWriter,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context as _, Result, bail, ensure};
use gewu_gpui::capture::{self, DocumentSession};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, ElementId, HeadlessAppContext, MouseButton,
    Pixels, PlatformTextSystem, Point, Render, Role, Size, Window,
    base::ThemeAppearance,
    div, point, px, size,
    test::{ElementSnapshot, TestEventExt as _, TestQueryExt as _, TestWindowExt as _},
};
use image::{
    ExtendedColorType, ImageEncoder as _,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};

use crate::report::Frame;

struct IdleWindow;

impl Render for IdleWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        div()
    }
}

/// Longer than GPUI's delay before it shows a tooltip.
const TOOLTIP_DELAY: Duration = Duration::from_secs(1);

pub type MenuOpener<'a> = &'a mut dyn FnMut(&mut CaptureSession) -> Result<()>;
pub type FrameVerifier<'a> = &'a mut dyn FnMut(&mut CaptureSession) -> Result<()>;

pub struct CaptureSession {
    app: HeadlessAppContext,
    doc: DocumentSession,
    idle: AnyWindowHandle,
    active_handle: AnyWindowHandle,
    settings: Option<AnyWindowHandle>,
    theme: String,
    appearance: ThemeAppearance,
    pub frames: Vec<Frame>,
    output: PathBuf,
}

impl CaptureSession {
    pub fn open(
        dataset: &Path,
        window_size: Option<Size<Pixels>>,
        text_system: Arc<dyn PlatformTextSystem>,
        output: PathBuf,
        theme: &str,
    ) -> Result<Self> {
        let mut app = HeadlessAppContext::with_platform(
            text_system,
            capture::assets(),
            gpui_kit::platform::current_headless_renderer,
        );
        let idle: AnyWindowHandle = app
            .open_window(size(px(1.), px(1.)), |_, cx| cx.new(|_| IdleWindow))?
            .into();
        let doc = app
            .update(|cx| capture::open_document(dataset.to_path_buf(), window_size, cx))
            .context("open document window")?;
        let active_handle = doc.window;

        let mut session = Self {
            app,
            doc,
            idle,
            active_handle,
            settings: None,
            theme: theme.to_owned(),
            appearance: capture::theme_appearance(theme).context("unknown theme")?,
            frames: Vec::new(),
            output,
        };
        if !session.app.update(|cx| capture::select_theme(theme, cx)) {
            bail!("unknown theme {theme:?}");
        }
        session.set_output(true)?;
        Ok(session)
    }

    pub fn elements(&mut self) -> Result<Vec<ElementSnapshot>> {
        self.update_active(|w, _| w.elements())
    }

    pub fn find_by(
        &mut self,
        matcher: impl Fn(&ElementSnapshot) -> bool,
        role: Option<Role>,
    ) -> Result<Option<ElementSnapshot>> {
        let elements = self.elements()?;
        Ok(elements
            .into_iter()
            .find(|el| matcher(el) && role.is_none_or(|r| el.role() == Some(r))))
    }

    pub fn require_by(
        &mut self,
        desc: &str,
        matcher: impl Fn(&ElementSnapshot) -> bool,
        role: Option<Role>,
    ) -> Result<ElementSnapshot> {
        if let Some(found) = self.find_by(matcher, role)? {
            return Ok(found);
        }
        let available: Vec<_> = self
            .elements()?
            .into_iter()
            .filter_map(|el| el.label().or_else(|| el.value()).map(str::to_owned))
            .collect();
        bail!(
            "missing {:?} {desc:?}. Available controls: {}",
            role,
            available.join(", ")
        )
    }

    pub fn require_label(&mut self, label: &str, role: Option<Role>) -> Result<ElementSnapshot> {
        self.require_by(
            label,
            |el| el.label() == Some(label) || el.value() == Some(label),
            role,
        )
    }

    pub fn click_label(&mut self, label: &str, role: Option<Role>) -> Result<()> {
        let center = self.require_label(label, role)?.bounds().center();
        self.click_point(center, MouseButton::Left)
    }

    pub fn click_field(&mut self, id: &'static str) -> Result<()> {
        let bounds = self.update_active(|w, _| visible_bounds(w, id))??;
        self.click_point(bounds.center(), MouseButton::Left)
    }

    pub fn click_point(&mut self, pos: Point<Pixels>, button: MouseButton) -> Result<()> {
        self.update_active(|w, cx| {
            w.pointer_move(pos, None, cx);
            w.pointer_down(pos, button, cx);
            w.pointer_up(pos, button, cx);
        })?;
        self.settle()
    }

    pub fn move_pointer(&mut self, pos: Point<Pixels>) -> Result<()> {
        self.update_active(|w, cx| w.pointer_move(pos, None, cx))?;
        self.settle()
    }

    /// Rest the pointer at `pos` until a tooltip there appears.
    pub fn hover(&mut self, pos: Point<Pixels>) -> Result<()> {
        // A header's tooltip element appears under the pointer, so it only sees the next move.
        self.move_pointer(pos - point(px(1.), px(0.)))?;
        self.move_pointer(pos)?;
        self.app.advance_clock(TOOLTIP_DELAY);
        self.settle()
    }

    pub fn click_cell(&mut self, column: &str, row: u64, button: MouseButton) -> Result<()> {
        let pos = self
            .app
            .update(|cx| capture::cell_point(&self.doc, column, row, cx))
            .with_context(|| format!("missing table cell ({column:?}, {row})"))?;
        self.click_point(pos, button)
    }

    pub fn header_bounds(&self, column: &str) -> Result<Bounds<Pixels>> {
        let app = self.app.app.borrow();
        capture::header_bounds(&self.doc, column, &app)
            .with_context(|| format!("missing table header {column:?}"))
    }

    pub fn click_header(&mut self, column: &str, button: MouseButton) -> Result<()> {
        let center = self.header_bounds(column)?.center();
        self.click_point(center, button)
    }

    pub fn table_dimensions(&self) -> Option<(u64, usize)> {
        let app = self.app.app.borrow();
        capture::table_dimensions(&self.doc, &app)
    }

    pub fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>) -> Result<()> {
        self.update_active(|w, cx| w.drag(from, to, cx))?;
        self.settle()
    }

    pub fn key(&mut self, keystroke: &str) -> Result<()> {
        self.update_active(|w, cx| w.press(keystroke, cx))?;
        self.settle()
    }

    /// Presses Tab until the control that `matcher` accepts has keyboard focus.
    pub fn tab_to(&mut self, desc: &str, matcher: impl Fn(&ElementSnapshot) -> bool) -> Result<()> {
        for _ in 0..120 {
            self.key("tab")?;
            let reached = self
                .elements()?
                .iter()
                .any(|el| matcher(el) && el.focused() == Some(true));
            if reached {
                return Ok(());
            }
        }
        bail!("Tab did not reach {desc:?}")
    }

    pub fn input(&mut self, text: &str) -> Result<()> {
        self.update_active(|w, cx| w.input(text, cx))?;
        self.settle()
    }

    pub fn action(&mut self, name: &str) -> Result<()> {
        self.update_active(|w, cx| {
            assert!(
                capture::dispatch_action(name, w, cx),
                "unknown action {name}"
            );
        })?;
        self.settle()
    }

    pub fn open_settings(&mut self) -> Result<()> {
        let before = self.app.update(|cx| cx.windows());
        self.app.update(capture::open_settings);
        let handle = match self.settings {
            Some(handle) => handle,
            None => {
                let handle = self
                    .app
                    .update(|cx| cx.windows().into_iter().find(|h| !before.contains(h)))
                    .context("missing settings window after preferences::open")?;
                self.settings = Some(handle);
                handle
            }
        };
        self.active_handle = handle;
        self.set_output(true)
    }

    pub fn snapshot(&mut self) -> Result<image::RgbaImage> {
        self.app.capture_screenshot(self.active_handle)
    }

    /// Computes window-local click coordinates for point `index` of `total` in `#scatter-plot`.
    pub fn scatter_point(
        &mut self,
        index: usize,
        total: usize,
        y_value: f32,
        y_min: f32,
        y_max: f32,
        log_y: bool,
    ) -> Result<Point<Pixels>> {
        let bounds = self.update_active(|w, _| w.find("scatter-plot").bounds())?;
        let (x0, y0, x1, y1) = (
            bounds.left().as_f32(),
            bounds.top().as_f32(),
            bounds.right().as_f32(),
            bounds.bottom().as_f32(),
        );
        let fraction = if log_y {
            (y_value / y_min).ln() / (y_max / y_min).ln()
        } else {
            (y_value - y_min) / (y_max - y_min)
        };
        let draw_w = x1 - x0 - 58.0;
        let draw_h = y1 - y0 - 33.0;
        let pad_x = (draw_w * 0.045).max(6.0);
        let pad_y = (draw_h * 0.045).max(6.0);
        let x = x0 + 50.0 + pad_x + (draw_w - 2.0 * pad_x) * (index as f32) / ((total - 1) as f32);
        let y = y0 + 8.0 + pad_y + (draw_h - 2.0 * pad_y) * (1.0 - fraction);
        Ok(gpui_kit::point(px(x), px(y)))
    }

    pub fn capture(
        &mut self,
        code: &str,
        label: &str,
        role: Option<Role>,
        active_only: bool,
        mut menu: Option<MenuOpener<'_>>,
        mut verify: Option<FrameVerifier<'_>>,
    ) -> Result<()> {
        for active in [true, false] {
            if !active && (active_only || self.theme.starts_with("high-contrast-")) {
                break;
            }
            let matches_name =
                |el: &ElementSnapshot| el.label() == Some(label) || el.value() == Some(label);
            self.set_output(active)?;
            if let Some(open_menu) = menu.as_deref_mut()
                && active
                && self.find_by(matches_name, role)?.is_none()
            {
                open_menu(self)?;
            }

            let target_label = if menu.is_some() && !active {
                if self.find_by(matches_name, role)?.is_some() {
                    bail!("menu survived window deactivation");
                }
                "menu dismissed".to_owned()
            } else {
                let target = self.require_label(label, role)?;
                ensure!(target.visible(), "{code}: {label:?} is not visible");
                label.to_owned()
            };

            if let Some(check) = verify.as_deref_mut() {
                check(self).with_context(|| format!("check {code} (active: {active})"))?;
            }
            self.save_frame(code, active, &target_label)?;
        }

        self.set_output(true)?;
        if let Some(open_menu) = menu
            && self
                .find_by(
                    |el| el.label() == Some(label) || el.value() == Some(label),
                    role,
                )?
                .is_none()
        {
            open_menu(self)?;
        }
        Ok(())
    }

    /// Check the actual focused control on the frame we save, after any refocusing
    /// or appearance changes. An input's editor owns focus inside its field frame.
    pub fn capture_focus(&mut self, code: &str, id: impl Into<ElementId>) -> Result<()> {
        self.set_output(true)?;
        let id = id.into();
        let target = self
            .update_active(|w, _| w.try_find(id.clone()))?
            .with_context(|| format!("{code}: missing {id:?}"))?;
        let focused = if let Some(focused) = target.focused() {
            focused && self.update_active(|w, _| w.last_input_was_keyboard())?
        } else {
            self.elements()?.iter().any(|el| {
                el.path().starts_with(target.path()) && el.visible() && el.focused() == Some(true)
            })
        };
        ensure!(
            target.visible() && focused,
            "{code}: expected visible keyboard focus on {id:?}"
        );
        self.save_frame(code, true, target.label().unwrap_or("focused field"))
    }

    /// Captures the frame right after clicking `label`, before the work that starts runs.
    pub fn capture_pending(&mut self, code: &str, label: &str) -> Result<()> {
        self.set_output(true)?;
        let at = self.require_label(label, None)?.bounds().center();
        self.update_active(|w, cx| {
            w.pointer_move(at, None, cx);
            w.pointer_down(at, MouseButton::Left, cx);
            w.pointer_up(at, MouseButton::Left, cx);
            w.render_frame(cx);
        })?;
        ensure!(
            self.find_by(|el| el.label() == Some(label), None)?
                .is_none(),
            "{code}: {label:?} still present after retry"
        );
        self.save_frame(code, true, "opening")
    }

    fn save_frame(&mut self, code: &str, active: bool, label: &str) -> Result<()> {
        if self.active_handle == self.doc.window && self.table_dimensions().is_some() {
            self.update_active(|w, _| check_document_layout(w))?
                .with_context(|| format!("check layout of {code} (active: {active})"))?;
        }
        let (installed, focused, scale, viewport) = self.update_active(|w, cx| {
            (
                capture::installed_theme_id(cx),
                w.is_window_active(),
                w.scale_factor(),
                w.viewport_size(),
            )
        })?;
        if installed != Some(&self.theme) || focused != active {
            bail!("unexpected frame for {code}: theme {installed:?}, active {focused}");
        }
        let image = self.snapshot()?;
        check_dimensions(code, &image, viewport, scale)?;
        let appearance = match self.appearance {
            ThemeAppearance::Light => "light",
            ThemeAppearance::Dark => "dark",
        };
        let frame = Frame::new(
            code,
            &self.theme,
            appearance,
            active,
            scale,
            image.dimensions(),
        );
        write_png(&image, &self.output.join(&frame.path))?;
        println!("{}\t{label}", frame.path);
        self.frames.push(frame);
        Ok(())
    }

    fn set_output(&mut self, active: bool) -> Result<()> {
        let target = if active {
            self.active_handle
        } else {
            self.idle
        };
        self.app
            .update_window(target, |_, w, _| w.activate_window())?;
        self.app.run_until_parked();
        self.app
            .update(|cx| capture::set_appearance(self.appearance, cx));
        self.settle()
    }

    fn settle(&mut self) -> Result<()> {
        self.app.run_until_parked();
        self.app.advance_clock(Duration::from_millis(280));
        for _ in 0..3 {
            self.app.run_until_parked();
            let handle = self.active_handle;
            self.app
                .update_window(handle, |_, w, cx| w.render_frame(cx))?;
        }
        Ok(())
    }

    pub fn update_active<R>(
        &mut self,
        f: impl FnOnce(&mut Window, &mut gpui_kit::App) -> R,
    ) -> Result<R> {
        let handle = self.active_handle;
        self.app.update_window(handle, |_, w, cx| f(w, cx))
    }
}

fn visible_bounds(window: &Window, id: &'static str) -> Result<Bounds<Pixels>> {
    let el = window
        .try_find(id)
        .with_context(|| format!("missing {id}"))?;
    let bounds = el.bounds();
    let viewport = Bounds::new(Point::default(), window.viewport_size());
    ensure!(
        el.visible() && !bounds.is_empty() && bounds.is_contained_within(&viewport),
        "{id} at {bounds} is not fully inside {viewport}"
    );
    Ok(bounds)
}

pub(super) fn check_dimensions(
    code: &str,
    image: &image::RgbaImage,
    viewport: Size<Pixels>,
    scale: f32,
) -> Result<()> {
    let expected = (
        (viewport.width.as_f32() * scale).round() as u32,
        (viewport.height.as_f32() * scale).round() as u32,
    );
    if image.dimensions() != expected {
        bail!(
            "unexpected dimensions for {code}: {:?}, expected {expected:?}",
            image.dimensions()
        );
    }
    Ok(())
}

pub(super) fn check_document_layout(window: &Window) -> Result<()> {
    let leading = if cfg!(target_os = "macos") {
        "document-title"
    } else {
        "desktop-menu"
    };
    let title = visible_bounds(window, leading)?;
    let search = visible_bounds(window, "table-search")?;
    let inspector = visible_bounds(window, "show-inspector")?;
    ensure!(
        title.right() <= search.left()
            && search.right() <= inspector.left()
            && (title.center().y - search.center().y).abs() <= px(1.)
            && (search.center().y - inspector.center().y).abs() <= px(1.),
        "expected a single toolbar row without overlap: {title}, {search}, {inspector}"
    );
    if window.try_find("filter-editor").is_some() {
        let editor = visible_bounds(window, "filter-editor")?;
        let cancel = visible_bounds(window, "cancel-filter")?;
        let apply = visible_bounds(window, "apply-filter")?;
        ensure!(
            cancel.is_contained_within(&editor)
                && apply.is_contained_within(&editor)
                && cancel.right() <= apply.left(),
            "filter buttons overlap or escape {editor}: {cancel}, {apply}"
        );
    }
    Ok(())
}

pub(super) fn write_png(image: &image::RgbaImage, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let writer = BufWriter::new(fs::File::create(path)?);
    PngEncoder::new_with_quality(writer, CompressionType::Fast, FilterType::Up).write_image(
        image.as_raw(),
        image.width(),
        image.height(),
        ExtendedColorType::Rgba8,
    )?;
    Ok(())
}
