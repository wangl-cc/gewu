# Keyboard shortcuts

Linux and Windows use Ctrl where macOS uses Command and Alt where it uses Option. A shortcut applies while focus is in the place its table names, and a place inside another, such as the grid inside a document, also uses the outer place's shortcuts.

## Changing shortcuts

To change a shortcut, create `keymap.json` in the same folder as `settings.json`:

| Platform | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/cc.loongw.Gewu` |
| Linux | `~/.config/gewu`, or `~/.var/app/cc.loongw.Gewu/config/gewu` for the Flatpak |
| Windows | `%APPDATA%\gewu` |

The file maps a command name from the tables below to a list of key sequences:

```json
{
  "gewu::EditFilter": ["secondary-e"],
  "gewu::ToggleRowNumbers": []
}
```

Use `secondary` for Command on macOS and Ctrl elsewhere. Other modifiers include `ctrl`, `alt`, `shift`, `fn` and `cmd` (Super on Linux and the Windows key on Windows). Join modifiers and the key with `-`, as in `ctrl--` for Ctrl and minus. Separate successive keystrokes with spaces, as in `secondary-k secondary-f`.

Use a single character, a function key from `f1` to `f35`, or a named key. An uppercase ASCII letter includes Shift. Named keys are `space`, `tab`, `enter`, `escape`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `left`, `right`, `up`, `down`, `back`, `forward`, `menu`, `cut`, `copy`, `paste`, `new`, `open` and `save`. The keyboard and desktop determine which keys reach Gewu.

Gewu reads the file at launch and reports unusable entries.

- An entry replaces the command's default keys in the same place. Use `[]` to remove all its shortcuts. An invalid key anywhere in a list invalidates the whole entry.
- A shortcut takes over an identical default in the same place. When two custom shortcuts conflict, Gewu tries commands in name order and each list from left to right. It keeps the accepted shortcuts. If all are rejected, the command keeps its available defaults.
- A shortcut cannot be the beginning of another shortcut where both apply. To use `secondary-g e` in a document, first move or disable Find Next, which uses `secondary-g`. Two sequences such as `secondary-k e` and `secondary-k f` can share a beginning.
- The fixed grid navigation keys below cannot start shortcuts for the grid, the document or the whole app.

## Everywhere

“None” means the command can be assigned a shortcut. “Unavailable” means the platform does not support the command and Gewu rejects a binding for it.

| Command | Name | macOS | Linux and Windows |
| --- | --- | --- | --- |
| Open | `gewu::OpenFiles` | Command-O | Ctrl+O |
| Get Info | `gewu::GetInfo` | Command-I | Ctrl+I |
| Settings | `gewu::Preferences` | Command-Comma | Ctrl+Comma |
| Close Window | `gewu::CloseWindow` | Command-W | Ctrl+W |
| Quit | `gewu::Quit` | Command-Q | Ctrl+Q |
| Toggle Full Screen | `gewu::ToggleFullScreen` | Control-Command-F | F11 |
| Minimize | `gewu::MinimizeWindow` | Command-M | None |
| Hide Gewu | `gewu::HideGewu` | Command-H | Unavailable |
| Hide Others | `gewu::HideOthers` | Command-Option-H | Unavailable |

## Document window

| Command | Name | macOS | Linux and Windows |
| --- | --- | --- | --- |
| Find | `input::Search` | Command-F | Ctrl+F |
| Find Next | `gewu::FindNext` | Command-G | Ctrl+G |
| Find Previous | `gewu::FindPrevious` | Command-Shift-G | Ctrl+Shift+G |
| Dismiss the innermost overlay or close Find | `input::Escape` | Escape | Escape |
| Filter Column… | `gewu::EditFilter` | Command-Option-F | Ctrl+Alt+F |
| Clear All Filters | `gewu::ClearFilters` | Command-Shift-L, Command-Option-L | Ctrl+Shift+L |
| Analyze Selected Column | `gewu::AnalyzeSelectedColumn` | Command-Option-I | Ctrl+Alt+I |
| Show Row Numbers | `gewu::ToggleRowNumbers` | Command-Option-R | Ctrl+Alt+R |
| Export… | `gewu::ExportTable` | Command-Shift-E | Ctrl+Shift+E |

The dismiss command closes one level at a time. For example, cancelling a hide confirmation from Visible columns returns to that list. While either dialog is open, it handles dismissal and its own controls, and other document commands are unavailable. With no overlay, dismissal clears an open Find and focuses the grid.

Some Linux desktops reserve Ctrl+Alt+L for locking the screen.

## Table grid

| Command | Name | macOS | Linux and Windows |
| --- | --- | --- | --- |
| Select All | `input::SelectAll` | Command-A | Ctrl+A |
| Copy | `input::Copy` | Command-C | Ctrl+C |
| Filter by Selected Value | `gewu::FilterSelection` | Command-Option-Shift-L | Ctrl+Alt+Shift+L |

The grid also moves the active cell with the arrow keys, Page Up and Page Down, Home and End for the first and last row, and Command or Ctrl with an arrow for the first or last row or column. Shift extends the selection. These keys cannot be changed.

Changing Copy or Select All here leaves text editing shortcuts and the Edit menu commands available. On macOS the Edit menu continues to show the standard text editing shortcuts.

## Scatter plot

| Command | Name | Keys |
| --- | --- | --- |
| Previous point | `gewu::PreviousPoint` | Left |
| Next point | `gewu::NextPoint` | Right |
| Select the point's cell | `gewu::RevealPoint` | Return, Space |

## Range histogram

| Command | Name | Keys |
| --- | --- | --- |
| Previous bin | `gewu::PreviousBin` | Left |
| Next bin | `gewu::NextBin` | Right |
| First bin | `gewu::FirstBin` | Home |
| Last bin | `gewu::LastBin` | End |
| Choose the bin | `gewu::ChooseBin` | Space, Return |
| Extend the range to the bin | `gewu::ExtendToBin` | Shift-Space, Shift-Return |

## Sort rules and columns lists

| Command | Name | macOS | Linux and Windows |
| --- | --- | --- | --- |
| Move earlier | `gewu::MoveRuleEarlier` | Option-Up | Alt+Up |
| Move later | `gewu::MoveRuleLater` | Option-Down | Alt+Down |
