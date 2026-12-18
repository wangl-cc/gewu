use image::{Rgb, RgbImage, Rgba};
use tempfile::tempdir;

use super::*;

#[test]
fn identical_pixels_survive_encoding_changes() -> Result<()> {
    let dir = tempdir()?;
    let old = dir.path().join("old.png");
    let new = dir.path().join("new.png");
    RgbImage::from_pixel(3, 2, Rgb([1, 2, 3])).save(&old)?;
    RgbaImage::from_pixel(3, 2, Rgba([1, 2, 3, 255])).save(&new)?;
    assert!(compare(&old, &old, 1., dir.path(), 0)?.is_empty());
    assert!(compare(&old, &new, 1., dir.path(), 0)?.is_empty());
    assert!(!dir.path().join("review").exists());
    Ok(())
}

#[test]
fn nearby_changes_share_a_crop_and_distant_changes_keep_their_context() -> Result<()> {
    let dir = tempdir()?;
    let old = dir.path().join("old.png");
    let new = dir.path().join("new.png");
    let mut image = RgbaImage::new(321, 175);
    image.save(&old)?;
    for (x, y) in [(0, 0), (15, 12), (320, 174)] {
        image.put_pixel(x, y, Rgba([0, 0, 0, 1]));
    }
    image.save(&new)?;
    let regions = compare(&old, &new, 2., dir.path(), 7)?;
    assert_eq!(regions.len(), 2);
    let first = &regions[0];
    assert_eq!((first.x, first.y), (0, 0));
    assert!(first.width >= 15 + 1 + 48 && first.height >= 12 + 1 + 48);
    let last = &regions[1];
    assert_eq!((last.x + last.width, last.y + last.height), (321, 175));
    assert!(first.x + first.width < last.x);
    for region in regions {
        let before = image::open(dir.path().join(&region.before))?.into_rgba8();
        let after = image::open(dir.path().join(&region.after))?.into_rgba8();
        assert_eq!(before, RgbaImage::new(region.width, region.height));
        assert_eq!(
            after,
            imageops::crop_imm(&image, region.x, region.y, region.width, region.height).to_image()
        );
    }
    Ok(())
}

#[test]
fn many_distant_changes_retain_even_the_last_pixel() -> Result<()> {
    let dir = tempdir()?;
    let old = dir.path().join("old.png");
    let new = dir.path().join("new.png");
    let mut image = RgbaImage::new(601, 1);
    image.save(&old)?;
    for x in (0..=600).step_by(120) {
        image.put_pixel(x, 0, Rgba([255; 4]));
    }
    image.save(&new)?;
    let regions = compare(&old, &new, 1., dir.path(), 1)?;
    assert_eq!(regions.len(), 1);
    assert_eq!(
        image::open(dir.path().join(&regions[0].after))?.into_rgba8(),
        image
    );
    Ok(())
}

#[test]
fn resizing_keeps_each_windows_original_dimensions() -> Result<()> {
    let dir = tempdir()?;
    let old = dir.path().join("old.png");
    let new = dir.path().join("new.png");
    RgbaImage::new(20, 30).save(&old)?;
    RgbaImage::new(30, 20).save(&new)?;
    let regions = compare(&old, &new, 1., dir.path(), 0)?;
    assert_eq!(regions.len(), 1);
    let region = &regions[0];
    assert_eq!(
        (region.x, region.y, region.width, region.height),
        (0, 0, 30, 20)
    );
    assert_eq!(
        image::image_dimensions(dir.path().join(&region.before))?,
        (20, 30)
    );
    assert_eq!(
        image::image_dimensions(dir.path().join(&region.after))?,
        (30, 20)
    );
    Ok(())
}
