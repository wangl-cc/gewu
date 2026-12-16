# Engineering guide

Keep each observable behavior at its owning boundary.

## Documentation

- Docs describe the current design and how to work with it. Update them in the same change as the code: the [product specification](../spec/interface.md) for product behavior, the [architecture](architecture.md) for a layer or ownership change, this guide for a rule, and [DEVELOPMENT.md](../../DEVELOPMENT.md) for build and verification commands. Change the specification first when Find, filtering or value semantics change, then Core and its tests.
- Discussions, plans and run logs belong in issues, pull requests and commit messages. Once a discussion settles, write the outcome into the document that owns it as a current rule, without the history of how it was reached. Docs never cite a discussion as the source of a rule, and they do not keep superseded designs: git history does.

## Model and ownership

- One clear model: each thing has one way to do it. When a concept is replaced, remove the old one from types, names, comments, tests and docs. A name means the same thing in every layer.
- Implement data semantics in Core using native Arrow types. New codecs have isolated Cargo features. Tests cover each supported feature alone and the no-codec case. Errors belong to the module that owns the failing operation and keep their source.
- Keep immutable snapshot reuse and filtered analyses in the application model. Preserve engine error categories through asynchronous work and into user-facing presentation; only a broken contract becomes an internal error. Cache successful analysis results within their owning filtered view.
- A window owns its jobs. Newer requests supersede older callbacks including failures, and a failure preserves the last successfully displayed result. A cancelled job changes no state when it finishes. Capture the displayed snapshot at the start of a copy or export.
- Each piece of state has one owner and one source of truth. Make illegal states unrepresentable: use enums for state machines, distinct types for source rows, display rows and column IDs, and validated constructors that cannot produce out-of-range values for zero rows or columns. Block stale results structurally, with a request identity or a single task slot, rather than by remembering to check.
- A table frame uses one layout for drawing and hit testing, and never shows a blank, partial or mixed frame when rows change. Protect source-row identity, column identity and displayed row order across sorting, filtering and scrolling. Use action and keybinding dispatch for commands, with every binding in the [keymap](../../crates/gewu-gpui/src/keymap/mod.rs), and keep rendering free of scheduling side effects.
- Build interface code from shared parts: text sizes, control heights and corner radii from the roles in `ui::style`, floating surfaces from `ui::container`, and controls from `ui`. Extend a shared part instead of styling one by hand in feature code. Keep feature-specific design constants such as popover widths beside their use. Spacing uses the `gap_*` and `p_*` steps. Fields mark focus with their border, through `input_frame`. Other focusable controls wear the ring in `ui::focus`, and containers that clip leave room for it. Every window keeps an element focused, so Tab always has a key context to start from: utility windows open through `platform::open_utility_window`, and a window with its own view, like a document, focuses itself and returns focus with `platform::restore_focus`. The [visual design specification](visual-design.md) defines the palette, geometry and control states.
- Add abstractions only at real seams, and split a file when it has more than one reason to change. Keep test setup out of product behavior. Choose platform services at startup, test pure logic directly and exercise interactions through a window. Keep test fixtures private to the narrowest module that shares them.

## Common changes

- **New analysis**: a row-order-independent kernel with a capability flag in Core, a method on the application model's filtered view that goes through the analysis cache, and an Inspector panel.
- A **new user-facing failure** belongs to the module that can distinguish its cause. Preserve the typed error and its source across tasks and the application model. Introduce an application error when the model adds a recovery decision or combines operations. Match the variants exhaustively where the UI supplies wording.
- **New file format**: Core `file/`, behind its own Cargo feature. A disabled format still compiles and reports that it is disabled. Update [file formats](../spec/file-formats.md) and the README format table.

## Code and tests

- Core and its benchmarks retain their existing lint policy. The application model and native UI inherit the workspace lint table. CI runs Clippy with warnings denied across the workspace on both GPUI backends and checks that Core and the application model do not depend on GPUI.
- Comments explain decisions. Public APIs document input ranges, errors and threading. Name design choices, behavioral thresholds and repeated measurements at their owner. Derive geometry from the relevant metric. Keep simple local arithmetic inline.
- Use `mod.rs` for multi-file modules. Put unit tests in `foo_tests.rs` beside `foo.rs` or `tests.rs` beside `mod.rs`. A module with several window workflows can group them by behavior in sibling files such as `sorting_tests.rs`, registered from `tests.rs`. Share setup in the owning test module or a `foo_fixture.rs` declared as `mod fixture`.
- Test observable behavior at the owning boundary. Use the crate’s integration suite for public API workflows and file round trips. Core semantics use in-memory Arrow fixtures so they run with every codec configuration. Cover relevant edges including zero rows, zero columns, very large row counts, empty strings versus nulls, a tiny window, a failed query and a discarded stale result.
- Keep one change per commit. Keep deletions, Core API changes, refactors and features in separate commits, and state in the commit message what was verified.
- Measure representative workloads on a real display after hot-path changes, and include the revision, workload, machine, display and observed percentiles in the commit or pull request.
