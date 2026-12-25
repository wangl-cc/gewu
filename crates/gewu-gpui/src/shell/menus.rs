//! One command list for the macOS menu bar and the in-window desktop menus.
use gpui_kit::{
    base::{TestSupportExt, input},
    component::menu::{DropdownMenu, PopupMenu},
    *,
};

use super::{
    ClearRecent, CloseWindow, Documents, GetInfo, HideGewu, HideOthers, ImportOptions,
    MinimizeWindow, OpenFiles, OpenRecent, Preferences, Quit, Reload, ShowAllApps,
    ToggleFullScreen, ZoomWindow,
};
use crate::{
    actions::*,
    ui::{self, style::RoleStyles},
};

pub(super) fn update_menus(cx: &App) {
    let recent = cx.global::<Documents>().recent.paths();
    let history = Menu::new("Open Recent").disabled(recent.is_empty()).items(
        recent
            .iter()
            .map(|path| {
                MenuItem::action(
                    dunce::simplified(path).display().to_string(),
                    OpenRecent(path.clone()),
                )
            })
            .chain([
                MenuItem::separator(),
                MenuItem::action("Clear Menu", ClearRecent),
            ]),
    );
    #[cfg(feature = "native-updates")]
    let updates = super::update::menu(cx);
    #[cfg(not(feature = "native-updates"))]
    let updates = Menu::new("Updates").disabled(true);
    let mut file = vec![
        MenuItem::action("Open…", OpenFiles),
        MenuItem::submenu(history),
        MenuItem::action("Reload", Reload),
        MenuItem::action("Import Options…", ImportOptions),
        MenuItem::action("Get Info…", GetInfo),
        MenuItem::action("Export…", ExportTable),
        MenuItem::separator(),
        MenuItem::action("Close Window", CloseWindow),
    ];
    let mut menus = Vec::new();
    if cx.platform_info().os == OperatingSystem::Mac {
        menus.push(Menu::new("Gewu").items([
            MenuItem::action("Settings…", Preferences),
            MenuItem::submenu(updates),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Gewu", HideGewu),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAllApps),
            MenuItem::separator(),
            MenuItem::action("Quit Gewu", Quit),
        ]));
    } else {
        file.extend([
            MenuItem::separator(),
            MenuItem::action("Settings…", Preferences),
            MenuItem::submenu(updates),
            MenuItem::action("Quit Gewu", Quit),
        ]);
    }
    menus.extend([
        Menu::new("File").items(file),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action("Find…", Find),
            MenuItem::action("Find Next", FindNext),
            MenuItem::action("Find Previous", FindPrevious),
        ]),
        Menu::new("View").items([
            MenuItem::action("Columns…", ManageColumns),
            MenuItem::action("Sort…", EditSort),
            MenuItem::separator(),
            MenuItem::action("Toggle Inspector", ShowInspector),
            MenuItem::action("Show Chart Inspector", ShowChartInspector),
            MenuItem::action("Analyze Selected Column", AnalyzeSelectedColumn),
            MenuItem::action("Show Row Numbers", ToggleRowNumbers)
                .checked(crate::preferences::Preferences::get(cx).show_row_numbers),
            MenuItem::separator(),
            MenuItem::action("Toggle Full Screen", ToggleFullScreen),
        ]),
        Menu::new("Filter").items([
            MenuItem::action("Filter Column…", EditFilter),
            MenuItem::action("Filter by Selected Value", FilterSelection),
            MenuItem::separator(),
            MenuItem::action("Clear All Filters", ClearFilters),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", MinimizeWindow),
            MenuItem::action("Zoom", ZoomWindow),
        ]),
    ]);
    cx.set_menus(menus);
}

// Leave room for the search field and Inspector at smaller window widths.
const FULL_MENU_WIDTH: Pixels = px(680.);

impl DropdownMenu for ui::Button {}

pub(super) fn toolbar(
    fallback: FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    // Only the top-level labels are static. Read recent paths and check marks
    // when opening the popup, not on every frame of a scrolling table.
    let labels = window.use_keyed_state("menu-labels", cx, |_, cx| {
        cx.get_menus()
            .unwrap_or_default()
            .into_iter()
            .map(|menu| menu.name)
            .collect::<Vec<_>>()
    });
    let menus = if window.viewport_size().width < FULL_MENU_WIDTH {
        vec![None]
    } else {
        labels.read(cx).iter().cloned().map(Some).collect()
    };
    div()
        .id("desktop-menu")
        .test_support()
        .role(Role::MenuBar)
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .pl_2()
        .children(menus.into_iter().map(|name| {
            let label = name.clone().unwrap_or_else(|| "Menu".into());
            let fallback = fallback.clone();
            // The popover takes focus before building its contents. Keep the mouse
            // target only until this menu opens or the same press closes it.
            let target = window.use_keyed_state(
                (ElementId::from("menu-target"), label.clone()),
                cx,
                |_, _| None::<FocusHandle>,
            );
            let pressed = target.clone();
            let dismissed = target.clone();
            let trigger = ui::ghost_button(label.clone(), label.clone(), false, false, cx)
                .h_control()
                .px_2()
                .rounded_control()
                .text_body()
                .child(label)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    pressed.update(cx, |state, cx| *state = window.focused(cx));
                })
                .dropdown_menu(move |popup, window, cx| {
                    let focus = target
                        .update(cx, |state, _| state.take())
                        .unwrap_or_else(|| fallback.clone());
                    let menus = cx.get_menus().unwrap_or_default();
                    let items = match &name {
                        Some(name) => menus
                            .into_iter()
                            .find(|menu| menu.name == *name)
                            .map(|menu| menu.items)
                            .unwrap_or_default(),
                        None => menus.into_iter().map(OwnedMenuItem::Submenu).collect(),
                    };
                    populate(
                        popup.action_context(focus.clone()),
                        &items,
                        &focus,
                        window,
                        cx,
                    )
                })
                .on_open_change(move |open, _, cx| {
                    if !open {
                        dismissed.update(cx, |state, _| *state = None);
                    }
                });
            ui::menu::sized(trigger)
        }))
}

fn populate(
    mut popup: PopupMenu,
    items: &[OwnedMenuItem],
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    for item in items {
        popup = match item {
            OwnedMenuItem::Separator => popup.separator(),
            OwnedMenuItem::SystemMenu(_) => continue,
            OwnedMenuItem::Submenu(menu) if menu.disabled => {
                popup.item(ui::menu::item(menu.name.clone(), false, None))
            }
            OwnedMenuItem::Submenu(menu) => {
                let items = menu.items.clone();
                let focus = focus.clone();
                popup.submenu(menu.name.clone(), window, cx, move |popup, window, cx| {
                    populate(popup, &items, &focus, window, cx)
                })
            }
            OwnedMenuItem::Action {
                name,
                action,
                checked,
                disabled,
                ..
            } => {
                let enabled = !disabled
                    && (window.is_action_available_in(&**action, focus, cx)
                        || cx.is_action_available(&**action));
                popup.item(
                    ui::menu::command(
                        name.clone(),
                        enabled,
                        action.boxed_clone(),
                        None,
                        focus,
                        window,
                    )
                    .checked(*checked),
                )
            }
        };
    }
    popup
}
