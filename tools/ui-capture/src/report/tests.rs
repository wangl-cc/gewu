use image::{Rgb, RgbImage, Rgba, RgbaImage};
use tempfile::tempdir;

use super::*;

fn fixture(dir: &Path, scenes: &[(&str, u8)]) -> Result<Report> {
    let mut report = Report::default();
    for &(scene, value) in scenes {
        let mut frame = Frame::new(scene, "default-light", "light", true, 2., (1, 1));
        frame.group = "overview".into();
        let path = dir.join(&frame.path);
        fs::create_dir_all(path.parent().unwrap())?;
        RgbaImage::from_pixel(1, 1, Rgba([value, 0, 0, 255])).save(path)?;
        report.frames.push(frame);
    }
    report.write(dir)?;
    Ok(report)
}

#[test]
fn failed_publication_preserves_previous_images() -> Result<()> {
    let output = tempdir()?;
    let root = output.path().canonicalize()?;
    let old = fixture(&root, &[("document", 1)])?;
    let image = root.join(&old.frames[0].path);
    let before = fs::read(&image)?;
    fs::create_dir(root.join("index.html"))?;

    let stage = tempdir()?;
    let report = fixture(stage.path(), &[("document", 2)])?;
    assert!(report.publish(stage, &root, ReviewMode::Full).is_err());
    assert_eq!(fs::read(image)?, before);
    Ok(())
}

#[test]
fn compares_pixels_and_keeps_only_current_frames_on_reimport() -> Result<()> {
    let old = tempdir()?;
    let new = tempdir()?;
    let out = tempdir()?;
    let old_root = old.path().canonicalize()?;
    let out_root = out.path().canonicalize()?.join("report");
    let previous = fixture(&old_root, &[("same", 0), ("changed", 1), ("removed", 2)])?;
    let mut report = fixture(new.path(), &[("same", 0), ("changed", 0), ("added", 3)])?;
    // Different encodings of opaque black should not create visual noise.
    RgbImage::from_pixel(1, 1, Rgb([0, 0, 0])).save(old_root.join(&previous.frames[0].path))?;
    report.compare(&old_root, new.path(), false)?;
    report.publish(new, &out_root, ReviewMode::Incremental)?;
    drop(old);
    let frames = report.frames;
    assert_eq!(frames[0].status, Some(Change::Unchanged));
    assert_eq!(frames[1].status, Some(Change::Changed));
    assert_eq!(frames[2].status, Some(Change::Added));
    assert_eq!(frames[3].status, Some(Change::Removed));
    let review = queue(&out_root)?;
    assert_eq!(review["items"].as_array().unwrap().len(), 3);
    assert_eq!(review["unchanged"], 1);
    let region = &frames[1].regions[0];
    assert!(out_root.join(&region.before).is_file());
    assert!(out_root.join(&region.after).is_file());
    for frame in &frames {
        assert!(out_root.join(&frame.path).is_file());
        if let Some(path) = &frame.baseline {
            assert!(out_root.join(path).is_file());
        }
    }
    let next = Report::load(&out_root)?;
    assert_eq!(next.frames.len(), 3);
    assert!(
        next.frames
            .iter()
            .all(|f| f.status.is_none() && f.baseline.is_none() && f.regions.is_empty())
    );
    Ok(())
}

#[test]
fn combines_platforms_without_allowing_duplicate_or_escaped_paths() -> Result<()> {
    let original = tempdir()?;
    let root = original.path().canonicalize()?;
    let stage = tempdir()?;
    let mut source = fixture(&root, &[("document", 0)])?;
    let mut combined = Report::default();
    combined.import(&root, stage.path())?;
    let frame = &mut source.frames[0];
    let original_path = root.join(&frame.path);
    frame.platform = if frame.platform == "linux" {
        "macos"
    } else {
        "linux"
    }
    .into();
    frame.path = frame.image_path();
    copy_image(&original_path, &root.join(&frame.path))?;
    source.write(&root)?;
    combined.import(&root, stage.path())?;
    combined.write(stage.path())?;
    assert_eq!(combined.frames.len(), 2);
    combined.import(&root, stage.path())?;
    assert!(combined.write(stage.path()).is_err());
    source.frames[0].path = "../other.png".into();
    source.write(&root)?;
    assert!(Report::default().import(&root, stage.path()).is_err());
    Ok(())
}

#[test]
fn embeds_metadata_as_data_for_offline_review() -> Result<()> {
    let dir = tempdir()?;
    let mut report = fixture(dir.path(), &[("document", 0)])?;
    report.frames[0].group = "</script><script>bad()".into();
    report.write(dir.path())?;
    let html = fs::read_to_string(dir.path().join("gallery.html"))?;
    assert!(!html.contains("__MANIFEST__"));
    assert!(!html.contains("</script><script>"));
    assert!(html.contains(&report.frames[0].path));
    Ok(())
}

fn queue(root: &Path) -> Result<serde_json::Value> {
    Ok(serde_json::from_slice(&fs::read(
        root.join("review.json"),
    )?)?)
}

#[test]
fn full_review_rotates_active_examples_even_when_unchanged() -> Result<()> {
    let dir = tempdir()?;
    let mut report = fixture(dir.path(), &[("one", 1), ("two", 2)])?;
    for frame in report.frames.clone() {
        for platform in ["linux", "macos"] {
            for active in [true, false] {
                let mut variant = frame.clone();
                variant.platform = platform.into();
                variant.active = active;
                variant.path = variant.image_path();
                if variant.path != frame.path {
                    copy_image(
                        &dir.path().join(&frame.path),
                        &dir.path().join(&variant.path),
                    )?;
                    report.frames.push(variant);
                }
            }
        }
    }
    for frame in &mut report.frames {
        frame.status = Some(Change::Unchanged);
    }
    review::prepare(&report, dir.path(), ReviewMode::Full)?;
    let data = queue(dir.path())?;
    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for (item, platform) in items.iter().zip(["linux", "macos"]) {
        assert_eq!(item["variants"].as_array().unwrap().len(), 1);
        assert_eq!(item["variants"][0]["platform"], platform);
        assert_eq!(item["variants"][0]["active"], true);
    }
    review::prepare(&report, dir.path(), ReviewMode::Incremental)?;
    assert_eq!(queue(dir.path())?["items"], serde_json::json!([]));
    Ok(())
}

#[test]
fn focused_comparison_ignores_other_groups_and_collapses_only_identical_pairs() -> Result<()> {
    let old = tempdir()?;
    let new = tempdir()?;
    let root = old.path().canonicalize()?;
    let mut previous = fixture(&root, &[("one", 1), ("two", 1), ("other", 1)])?;
    previous.frames[2].group = "chart".into();
    let mut current = fixture(new.path(), &[("one", 0), ("two", 0)])?;
    for (report, path) in [(&mut previous, root.as_path()), (&mut current, new.path())] {
        for index in 0..2 {
            let mut frame = report.frames[index].clone();
            let source = path.join(&frame.path);
            frame.active = false;
            frame.path = frame.image_path();
            copy_image(&source, &path.join(&frame.path))?;
            report.frames.push(frame);
        }
        report.write(path)?;
    }
    // Same after, different before. Keep both examples for scene two.
    RgbaImage::from_pixel(1, 1, Rgba([2, 0, 0, 255])).save(root.join(&previous.frames[4].path))?;
    current.compare(&root, new.path(), true)?;
    review::prepare(&current, new.path(), ReviewMode::Incremental)?;
    let data = queue(new.path())?;
    assert_eq!(data["total"], 4);
    let items = &data["items"];
    assert_eq!(items[0]["variants"].as_array().unwrap().len(), 1);
    assert_eq!(
        items[0]["variants"][0]["duplicates"][0],
        current.frames[2].path
    );
    assert_eq!(items[1]["variants"].as_array().unwrap().len(), 2);
    Ok(())
}

#[test]
fn attaches_partial_review_only_with_valid_evidence() -> Result<()> {
    use serde_json::json;

    let dir = tempdir()?;
    let root = dir.path();
    let report = fixture(root, &[("one", 1), ("two", 2)])?;
    review::prepare(&report, root, ReviewMode::Full)?;
    let original = queue(root)?;
    let path = &report.frames[0].path;
    let notes = root.join("notes.json");
    let audit = json!({
        "inspected":[path],
        "findings":[{"frame":path,"kind":"issue","title":"</script><script>","detail":"before","crop":[0,0,1,1]}]
    });
    fs::write(&notes, audit.to_string())?;
    attach_findings(root, &notes)?;
    let reviewed = queue(root)?;
    assert_eq!(reviewed["items"], original["items"]);
    assert_eq!(reviewed["audit"], audit);
    let html = fs::read_to_string(root.join("index.html"))?;
    assert!(!html.contains("</script><script>"));
    assert!(!html.contains("__REVIEW__"));
    for (key, value) in [
        ("/inspected", json!([path, path])),
        ("/inspected", json!(["../unknown.png"])),
        ("/findings/0/frame", json!(report.frames[1].path)),
        ("/findings/0/crop", json!([0, 0, 0, 1])),
        ("/findings/0/crop", json!([u32::MAX, 0, 1, 1])),
    ] {
        let mut invalid = audit.clone();
        *invalid.pointer_mut(key).unwrap() = value;
        fs::write(&notes, invalid.to_string())?;
        assert!(attach_findings(root, &notes).is_err());
        assert_eq!(reviewed, queue(root)?);
        assert_eq!(html, fs::read_to_string(root.join("index.html"))?);
    }
    Ok(())
}
