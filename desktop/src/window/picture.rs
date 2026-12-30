//! Writes what the window drew to a PNG file: the pictures that a script takes.

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use eframe::egui::ColorImage;

/// Writes `image` to a new file at `path`.
pub fn write(path: &Path, image: &ColorImage) -> io::Result<()> {
    let (width, height) = (image.width() as u32, image.height() as u32);
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(image.as_raw())?;
    Ok(writer.finish()?)
}
