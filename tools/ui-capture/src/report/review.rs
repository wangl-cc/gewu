//! A short inspection queue alongside the exhaustive frame manifest.
use super::*;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ReviewMode {
    Full,
    Incremental,
}

#[derive(Serialize, Deserialize)]
struct Review {
    mode: ReviewMode,
    total: usize,
    unchanged: usize,
    items: Vec<Item>,
    audit: Option<Audit>,
}

#[derive(Serialize, Deserialize)]
struct Item {
    group: String,
    scene: String,
    variants: Vec<Variant>,
}

#[derive(Serialize, Deserialize)]
struct Variant {
    #[serde(flatten)]
    frame: Frame,
    duplicates: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Audit {
    inspected: Vec<String>,
    findings: Vec<Finding>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    frame: String,
    kind: Kind,
    title: String,
    detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crop: Option<[u32; 4]>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Issue,
    Question,
}

pub(super) fn prepare(report: &Report, out: &Path, mode: ReviewMode) -> Result<()> {
    let mut scenes = BTreeMap::new();
    for frame in &report.frames {
        let skip = match mode {
            ReviewMode::Full => frame.status == Some(Change::Removed),
            ReviewMode::Incremental => frame.status == Some(Change::Unchanged),
        };
        if !skip {
            scenes
                .entry((&frame.group, &frame.scene))
                .or_insert_with(Vec::new)
                .push(frame);
        }
    }
    let mut items = Vec::new();
    for ((group, scene), mut frames) in scenes {
        let variants = match mode {
            ReviewMode::Full => {
                // Rotate through palettes and platforms. Inactive menus have already closed.
                frames.sort_by_key(|f| (&f.theme, &f.platform));
                let active: Vec<_> = frames.iter().copied().filter(|f| f.active).collect();
                let pool = if active.is_empty() { &frames } else { &active };
                vec![Variant {
                    frame: pool[items.len() % pool.len()].clone(),
                    duplicates: Vec::new(),
                }]
            }
            ReviewMode::Incremental => distinct_pairs(frames, out)?,
        };
        items.push(Item {
            group: group.clone(),
            scene: scene.clone(),
            variants,
        });
    }
    let review = Review {
        mode,
        total: report.frames.len(),
        unchanged: report
            .frames
            .iter()
            .filter(|f| f.status == Some(Change::Unchanged))
            .count(),
        items,
        audit: None,
    };
    write(out, &review)
}

// Only collapse byte-identical evidence, including the previous frame. Keep each
// alias so an agent can trace a shared change back to every affected variant.
fn distinct_pairs(frames: Vec<&Frame>, out: &Path) -> Result<Vec<Variant>> {
    let mut variants: Vec<Variant> = Vec::new();
    let mut seen = std::collections::HashMap::new();
    for frame in frames {
        let before = frame
            .baseline
            .as_ref()
            .map(|p| fs::read(out.join(p)))
            .transpose()?;
        let key = (
            frame.status,
            frame.scale.to_bits(),
            before,
            fs::read(out.join(&frame.path))?,
        );
        let next = variants.len();
        let index = *seen.entry(key).or_insert(next);
        if index == next {
            variants.push(Variant {
                frame: frame.clone(),
                duplicates: Vec::new(),
            });
        } else {
            variants[index].duplicates.push(frame.path.clone());
        }
    }
    Ok(variants)
}

pub fn attach_findings(root: &Path, notes: &Path) -> Result<()> {
    let mut review: Review = serde_json::from_slice(&fs::read(root.join("review.json"))?)?;
    let report: Report = serde_json::from_slice(&fs::read(root.join("manifest.json"))?)?;
    let audit: Audit = serde_json::from_slice(&fs::read(notes)?)?;
    let paths: HashSet<_> = report.frames.iter().map(|f| f.path.as_str()).collect();
    let mut inspected = HashSet::new();
    ensure!(!audit.inspected.is_empty(), "list the reviewed frame paths");
    for path in &audit.inspected {
        ensure!(
            paths.contains(path.as_str()) && root.join(path).is_file(),
            "unknown or missing frame {path}"
        );
        ensure!(inspected.insert(path), "duplicate inspection {path}");
    }
    for finding in &audit.findings {
        ensure!(
            inspected.contains(&finding.frame),
            "finding cites an unreviewed frame {}",
            finding.frame
        );
        ensure!(
            !finding.title.trim().is_empty() && !finding.detail.trim().is_empty(),
            "a finding needs a title and detail"
        );
        if let Some([x, y, w, h]) = finding.crop {
            let (width, height) = image::image_dimensions(root.join(&finding.frame))?;
            ensure!(
                w > 0
                    && h > 0
                    && x.checked_add(w).is_some_and(|end| end <= width)
                    && y.checked_add(h).is_some_and(|end| end <= height),
                "invalid crop for {}",
                finding.frame
            );
        }
    }
    review.audit = Some(audit);
    write(root, &review)
}

fn write(root: &Path, review: &Review) -> Result<()> {
    let data = serde_json::to_string_pretty(review)?;
    let html = include_str!("review.html").replacen("__REVIEW__", &data.replace('<', "\\u003c"), 1);
    fs::write(root.join("review.json"), data)?;
    fs::write(root.join("index.html"), html)?;
    println!("{} scenes queued for visual review", review.items.len());
    Ok(())
}
