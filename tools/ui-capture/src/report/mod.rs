//! A report owns its images. Imported reports never need to stay at the same path.
mod review;
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, ensure};
pub use review::{ReviewMode, attach_findings};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[serde(rename_all = "lowercase")]
enum Change {
    Added,
    Removed,
    Changed,
    Unchanged,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Frame {
    platform: String,
    pub group: String,
    scene: String,
    theme: String,
    appearance: String,
    active: bool,
    scale: f32,
    width: u32,
    height: u32,
    pub path: String,
    status: Option<Change>,
    baseline: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    regions: Vec<crate::diff::Region>,
}

impl Frame {
    pub fn headless(
        scene: &str,
        theme: &str,
        appearance: &str,
        active: bool,
        scale: f32,
        (width, height): (u32, u32),
    ) -> Self {
        let mut frame = Self {
            platform: env::consts::OS.into(),
            group: String::new(),
            scene: scene.into(),
            theme: theme.into(),
            appearance: appearance.into(),
            active,
            scale,
            width,
            height,
            path: String::new(),
            status: None,
            baseline: None,
            regions: Vec::new(),
        };
        frame.path = frame.image_path();
        frame
    }

    // The scene, platform, theme and window state identify a frame across runs.
    // A change to scale or dimensions should show up as a change to that frame.
    fn image_path(&self) -> String {
        let state = if self.active { "active" } else { "inactive" };
        format!(
            "screenshots/{}/{}/{state}/{}.png",
            self.platform, self.theme, self.scene
        )
    }

    fn source(&self, root: &Path) -> Result<PathBuf> {
        for id in [&self.platform, &self.theme, &self.scene] {
            ensure!(
                !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
                "invalid image identifier {id:?}"
            );
        }
        ensure!(
            self.path == self.image_path(),
            "unexpected frame path {}",
            self.path
        );
        let path = root
            .join(&self.path)
            .canonicalize()
            .with_context(|| format!("missing {}", self.path))?;
        ensure!(
            path.starts_with(root),
            "image outside report: {}",
            self.path
        );
        ensure!(
            image::image_dimensions(&path)? == (self.width, self.height),
            "wrong dimensions for {}",
            self.path
        );
        Ok(path)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Report {
    pub frames: Vec<Frame>,
}

impl Report {
    fn load(root: &Path) -> Result<Self> {
        let mut report: Self = serde_json::from_slice(&fs::read(root.join("manifest.json"))?)?;
        // A previous comparison may itself be the next baseline.
        report.frames.retain(|f| f.status != Some(Change::Removed));
        for frame in &mut report.frames {
            frame.status = None;
            frame.baseline = None;
            frame.regions.clear();
        }
        report.check_unique()?;
        Ok(report)
    }

    fn check_unique(&self) -> Result<()> {
        let mut seen = HashSet::new();
        for frame in &self.frames {
            ensure!(seen.insert(&frame.path), "duplicate frame {}", frame.path);
        }
        Ok(())
    }

    pub fn import(&mut self, root: &Path, out: &Path) -> Result<()> {
        for frame in Self::load(root)?.frames {
            copy_image(&frame.source(root)?, &out.join(&frame.path))?;
            self.frames.push(frame);
        }
        Ok(())
    }

    pub fn flatpak(&mut self, png: &Path, out: &Path) -> Result<()> {
        let image = image::load_from_memory_with_format(&fs::read(png)?, image::ImageFormat::Png)?;
        let mut frame = Frame {
            platform: "linux".into(),
            group: "flatpak".into(),
            scene: "flatpak-x11".into(),
            theme: "system".into(),
            appearance: "system".into(),
            active: true,
            scale: 1.,
            width: image.width(),
            height: image.height(),
            path: String::new(),
            status: None,
            baseline: None,
            regions: Vec::new(),
        };
        frame.path = frame.image_path();
        copy_image(png, &out.join(&frame.path))?;
        self.frames.push(frame);
        Ok(())
    }

    pub fn compare(&mut self, root: &Path, out: &Path, limit_to_capture: bool) -> Result<()> {
        let mut previous = BTreeMap::new();
        // A focused capture does not remove other platforms, groups or themes.
        // Explicit --report inputs describe a complete snapshot instead.
        for frame in Self::load(root)?.frames {
            if limit_to_capture
                && !self.frames.iter().any(|f| {
                    f.platform == frame.platform && f.theme == frame.theme && f.group == frame.group
                })
            {
                continue;
            }
            let path = frame.source(root)?;
            let local = format!("baseline/{}", frame.path);
            copy_image(&path, &out.join(&local))?;
            previous.insert(frame.path.clone(), (frame, local));
        }
        for (id, frame) in self.frames.iter_mut().enumerate() {
            let Some((old, local)) = previous.remove(&frame.path) else {
                frame.status = Some(Change::Added);
                continue;
            };
            frame.regions = crate::diff::compare(
                &out.join(&local),
                &out.join(&frame.path),
                frame.scale,
                out,
                id,
            )?;
            let same = frame.scale == old.scale && frame.regions.is_empty();
            frame.status = Some(if same {
                Change::Unchanged
            } else {
                Change::Changed
            });
            frame.baseline = Some(local);
        }
        for (_, (mut frame, local)) in previous {
            frame.status = Some(Change::Removed);
            frame.path = local.clone();
            frame.baseline = Some(local);
            self.frames.push(frame);
        }
        Ok(())
    }

    pub fn publish(&self, stage: &Path, out: &Path, mode: ReviewMode) -> Result<()> {
        self.write(stage)?;
        review::prepare(self, stage, mode)?;
        let mut files = Vec::new();
        for frame in &self.frames {
            files.push(frame.path.as_str());
            for region in &frame.regions {
                files.extend([region.before.as_str(), region.after.as_str()]);
            }
            if frame.status != Some(Change::Removed)
                && let Some(previous) = &frame.baseline
            {
                files.push(previous);
            }
        }
        files.extend(["manifest.json", "gallery.html", "review.json", "index.html"]);
        for file in files {
            let dest = out.join(file);
            let parent = dest.parent().context("missing report directory")?;
            fs::create_dir_all(parent)?;
            ensure!(
                parent.canonicalize()?.starts_with(out),
                "output outside report directory"
            );
            fs::rename(stage.join(file), dest)?;
        }
        println!(
            "{} frames · {}",
            self.frames.len(),
            out.join("index.html").display()
        );
        Ok(())
    }

    fn write(&self, out: &Path) -> Result<()> {
        self.check_unique()?;
        ensure!(!self.frames.is_empty(), "no frames selected");
        let data = serde_json::to_string_pretty(self)?;
        let html = include_str!("../gallery.html").replacen(
            "__MANIFEST__",
            &data.replace('<', "\\u003c"),
            1,
        );
        fs::write(out.join("manifest.json"), data)?;
        fs::write(out.join("gallery.html"), html)?;

        Ok(())
    }
}

fn copy_image(source: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest.parent().context("missing image directory")?)?;
    fs::copy(source, dest)?;
    Ok(())
}

#[cfg(test)]
mod tests;
