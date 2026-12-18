//! Locate changed pixels before handing a small set of paired crops to a reviewer.
use std::{fs, path::Path};

use anyhow::{Result, ensure};
use image::{ImageFormat, RgbaImage, imageops};
use serde::{Deserialize, Serialize};

/// Bounds are in current image pixels. A resize retains both complete images.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub before: String,
    pub after: String,
}

pub fn compare(
    previous: &Path,
    current: &Path,
    scale: f32,
    output: &Path,
    id: usize,
) -> Result<Vec<Region>> {
    let old = fs::read(previous)?;
    let new = fs::read(current)?;
    if old == new {
        return Ok(Vec::new());
    }
    ensure!(scale.is_finite() && scale > 0., "invalid screenshot scale");
    let before = image::load_from_memory_with_format(&old, ImageFormat::Png)?.into_rgba8();
    let after = image::load_from_memory_with_format(&new, ImageFormat::Png)?.into_rgba8();
    let (right, bottom) = after.dimensions();
    let full = Rect {
        left: 0,
        top: 0,
        right,
        bottom,
    };
    let boxes = if before.dimensions() != after.dimensions() {
        vec![full]
    } else {
        changed_regions(&before, &after, scale, full)
    };

    let mut regions = Vec::new();
    if !boxes.is_empty() {
        fs::create_dir_all(output.join("review"))?;
    }
    for (index, area) in boxes.into_iter().enumerate() {
        let region = Region {
            x: area.left,
            y: area.top,
            width: area.right - area.left,
            height: area.bottom - area.top,
            before: format!("review/{id}-{index}-before.png"),
            after: format!("review/{id}-{index}-after.png"),
        };
        if area == full {
            fs::copy(previous, output.join(&region.before))?;
            fs::copy(current, output.join(&region.after))?;
        } else {
            for (image, name) in [(&before, &region.before), (&after, &region.after)] {
                imageops::crop_imm(image, region.x, region.y, region.width, region.height)
                    .to_image()
                    .save(output.join(name))?;
            }
        }
        regions.push(region);
    }
    Ok(regions)
}

#[derive(Clone, Copy, PartialEq)]
struct Rect {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl Rect {
    fn touches(self, other: Self) -> bool {
        self.left <= other.right
            && other.left <= self.right
            && self.top <= other.bottom
            && other.top <= self.bottom
    }

    fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

fn changed_regions(before: &RgbaImage, after: &RgbaImage, scale: f32, full: Rect) -> Vec<Rect> {
    // Scan short spans instead of generating a box for every antialiased pixel.
    // Keep a margin of one control height around the change, at any backing scale.
    let pad = (24. * scale).round().max(1.) as u32;
    let stride = after.width() as usize * 4;
    let rows = before
        .as_raw()
        .chunks_exact(stride)
        .zip(after.as_raw().chunks_exact(stride));
    let mut boxes = Vec::new();
    for (y, (old, new)) in rows.enumerate() {
        if old == new {
            continue;
        }
        let span = pad as usize * 4;
        for (column, (a, b)) in old.chunks(span).zip(new.chunks(span)).enumerate() {
            if a == b {
                continue;
            }
            let x = column as u32 * pad;
            let y = y as u32;
            let mut area = Rect {
                left: x.saturating_sub(pad),
                right: x.saturating_add(pad).saturating_add(pad).min(full.right),
                top: y.saturating_sub(pad),
                bottom: (y + 1).saturating_add(pad).min(full.bottom),
            };
            // A union can bridge two previously separate regions.
            while let Some(i) = boxes.iter().position(|&other| area.touches(other)) {
                area = area.union(boxes.swap_remove(i));
            }
            boxes.push(area);
            // For widespread changes show the whole window, never drop later differences.
            if boxes.len() > 4 {
                return vec![full];
            }
        }
    }
    boxes.sort_by_key(|area| (area.top, area.left));
    boxes
}

#[cfg(test)]
#[path = "diff_tests.rs"]
mod tests;
