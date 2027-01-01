//! The pictures a script takes of the window: asked of the drawing, which hands each over
//! with one of the next frames, and then written as PNG files.

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::ColorImage;
use egui::mutex::Mutex;

/// A picture of the window, and the file it is for.
pub type Picture = (PathBuf, Arc<ColorImage>);

/// The pictures that were asked for and have come, and are not written yet.
#[derive(Clone, Default)]
pub struct Pictures(Arc<Mutex<Vec<Picture>>>);

impl Pictures {
    /// Asks for a picture of what is drawn; it comes with one of the next frames.
    pub fn ask(&self, ctx: &egui::Context, file: PathBuf) {
        let come = self.clone();
        // Only handed on here: this runs in the middle of the drawing.
        let taken = move |image: Arc<ColorImage>| come.put((file, image));
        let callback = egui::ScreenshotCallback::new(taken);
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
    }

    /// A picture has come.
    pub fn put(&self, picture: Picture) {
        self.0.lock().push(picture);
    }

    /// Writes the pictures that have come, and says of each what became of it.
    pub fn write(&self) -> Vec<String> {
        let come = std::mem::take(&mut *self.0.lock());
        let said = |(file, image): Picture| match write(&file, &image) {
            Ok(()) => format!("Picture written: {}", file.display()),
            Err(e) => format!("No picture {}: {e}", file.display()),
        };
        come.into_iter().map(said).collect()
    }
}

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
