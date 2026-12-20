# Engineering guide

Use the [architecture](architecture.md) to find the owner of a change and [Development](../../DEVELOPMENT.md) for build and verification commands.

## Documentation

Update the document that owns a decision in the same change as the code. Keep product behavior in the [specifications](../spec/interface.md), ownership in the architecture and engineering conventions here. For changes to Find, filtering or value semantics, update the specification first, then Core and its tests.

Describe the current design. Link to the source of a rule instead of duplicating it. Keep discussions, plans and run logs in issues, pull requests or commit messages. Git history preserves superseded designs.

## State and errors

- Give each concept one name and each piece of state one owner. Remove replaced concepts from types, callers, tests and documentation. Add abstractions at real boundaries and split files with independent reasons to change.
- Use enums for transitions, distinct types for source rows, display rows and column IDs, and validated constructors that also handle empty tables. Guard asynchronous results with request identity or a single task slot. Superseded and cancelled work must never publish, even on failure.
- Define a failure where its cause is known. Preserve the typed error and source across tasks. Add an application error when the model combines operations or decides how to recover. Reserve internal errors for broken contracts. Match variants exhaustively where the UI supplies wording.
- Explain decisions in comments. Document public input ranges, errors and threading in Rustdoc. Name behavioral thresholds and repeated measurements where they are chosen. Keep simple local arithmetic inline.

## Extending the model

- **Analysis.** Implement a row-order-independent operation on native Arrow values in Core and expose its availability through column capabilities. Cache successful results on the application model’s filtered view and present them in the Inspector.
- **File format.** Give the Core codec its own Cargo feature. Disabled formats must still compile and report that they are disabled. Update the [format specification](../spec/file-formats.md) and [README table](../../README.md#file-formats-and-limits). Test each codec alone and the build without codecs.

## Window behavior

- Choose platform services at startup. Keep test setup out of product behavior. Dispatch commands through actions and register bindings in the [keymap](../../crates/gewu-gpui/src/keymap).
- Keep scheduling out of rendering. Paint and hit-test one complete frame from the same layout. Check for blank, partial or mixed frames during scrolling and row changes.
- Extend [shared controls](../../crates/gewu-gpui/src/ui) for common behavior. Derive geometry from shared style roles and spacing steps. Keep feature-specific sizes such as popover widths beside their use. Check states against the [visual design](visual-design.md).
- Use the [shared window frame](../../crates/gewu-gpui/src/platform/window.rs) to give Tab a starting point. Choose a utility window for titled content or a dialog for a message and actions. Restore focus when a menu, panel or dialog closes.

## Tests and review

Test pure logic directly, public workflows and file round trips in the crate’s integration suite, and interactions through a window. Use in-memory Arrow fixtures for Core semantics across codec configurations. Consider zero rows or columns, very large tables, empty strings versus nulls, narrow windows, failed queries and stale completions.

Use `mod.rs` for multi-file modules. Put unit tests in `foo_tests.rs` beside `foo.rs` or `tests.rs` beside `mod.rs`. For larger window suites, group workflows by behavior in sibling files and register them from `tests.rs`. Keep fixtures private to the smallest shared test module or a `foo_fixture.rs` declared as `mod fixture`.

Core and its benchmarks keep their own lint policy. The application model and UI inherit workspace lints. Test the default backend, lint and build the fallback separately as described in [Development](../../DEVELOPMENT.md#test-and-lint), and keep Core and App free of GPUI dependencies.

Keep one change per commit. Separate deletions, Core API changes, refactors and features. State what was verified in each commit. After hot-path changes, [measure representative workloads](../../crates/gewu-gpui/benches/README.md#measure-scrolling-on-macos) on a real display and report the revision, workload, machine, display and percentiles in the commit or pull request.
