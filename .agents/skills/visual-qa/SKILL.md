---
name: visual-qa
description: Review Gewu's rendered UI when asked for visual QA, a screenshot review, or visual regression triage. Use a supplied baseline for changes or sample representative scenes for a full review. Skip code-only reviews and ordinary implementation work.
---

# Gewu visual QA

Return a short, evidence-backed list of issues and design decisions. Leave fixes and acceptance of a new baseline to the user unless explicitly authorized.

## Prepare

Read [the capture guide](../../../tools/ui-capture/README.md) and the relevant [interface requirements](../../../docs/spec/interface.md). Run from the repository root. Use a fresh output directory for each capture. Keep the supplied report and baseline unchanged.

- For a change, inspect the diff and compare matching scenes, platform and build conditions with `--baseline DIR`. Without a suitable reference, run a full review and state that regressions cannot be attributed to the change.
- For a broad review, use `--review full`. To reuse supplied images, add `--report DIR` for each distinct input. If the user provided an existing incremental report, inspect its queue directly to retain the before/after pairs.
- When verification includes code changes, run the relevant GPUI tests and capture the affected groups. Report a failed check separately from visual findings. Never review stale output after a failed capture.

## Inspect

Read `review.json`. For every queued variant, inspect the actual image with a vision-capable tool. For an incremental review inspect every before/after region and enough of the complete frame to see its context. Review added and removed screens too. Group identical causes across platforms and themes. If there are no differences, say so without claiming the baseline is visually correct.

In a full review, check one representative per scene even when unchanged. Use thumbnails to scan composition and inspect suspect controls at original resolution. Follow up in `manifest.json` for other themes, inactive windows and the other platform when relevant. Look for obscured content, misplaced controls, ambiguous selection or focus, illegible labels and platform-specific wording. Distinguish expected scrolling, ellipses and overlays from defects. Headless images omit system window decorations.

## Record

Write a temporary JSON file in the [findings format](../../../tools/ui-capture/README.md#record-a-review). List only frame paths actually inspected. Keep partial coverage explicit. Cite the visible symptom, location, expected behavior and a reproduction hint for each finding. Separate demonstrable issues from requests for design judgment. Never infer that an interaction works or fails from a still image alone.

Attach notes to the new report with `cargo run --locked -p gewu-ui-capture -- --output DIR --findings FILE`. If reviewing someone else's report, use a working copy. Return the local index link, the checks and actual coverage, the most consequential findings and any unresolved limitations. Do not publish screenshots or send them to another service.
