//! Unpacks image files a few rows at a time. In a browser there is no thread
//! for it, and a large image takes longer than a frame.

use std::io::Cursor;

use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::{JpegDecoder, ScanlineReadStatus};

use super::Image;

/// So many pixels are unpacked in one step.
const PIXELS_PER_STEP: usize = 1 << 16;

/// An image file that is being unpacked.
pub struct ImageReader(Kind);

enum Kind {
    Png {
        reader: Box<png::Reader<Cursor<Vec<u8>>>>,
        image: Image,
    },
    Jpeg {
        reader: Box<JpegDecoder<ZCursor<Vec<u8>>>>,
        image: Image,
        row: usize,
    },
    /// In one go, for the rare kinds that cannot be read by rows.
    Whole(Vec<u8>),
}

fn empty(width: usize, height: usize) -> Image {
    Image {
        width: width as u32,
        height: height as u32,
        rgba: Vec::with_capacity(width * height * 4),
        nearest: false,
    }
}

impl ImageReader {
    pub fn new(bytes: Vec<u8>) -> Self {
        let kind = match bytes.as_slice() {
            [0x89, b'P', b'N', b'G', ..] => png(&bytes),
            [0xFF, 0xD8, ..] => jpeg(&bytes),
            _ => None,
        };
        Self(kind.unwrap_or(Kind::Whole(bytes)))
    }

    /// Goes on for a millisecond or so. Gives the image once it is complete.
    pub fn step(&mut self) -> Option<Result<Image, String>> {
        match self.go_on() {
            Ok(None) => None,
            Ok(Some(image)) => Some(Ok(image)),
            Err(error) => Some(Err(error)),
        }
    }

    fn go_on(&mut self) -> Result<Option<Image>, String> {
        match &mut self.0 {
            Kind::Png { reader, image } => {
                let (color, _) = reader.output_color_type();
                let rows = (PIXELS_PER_STEP / image.width as usize).max(1);
                for _ in 0..rows {
                    let row = reader.next_row().map_err(|error| error.to_string())?;
                    let Some(row) = row else {
                        break;
                    };
                    match color {
                        png::ColorType::Rgba => image.rgba.extend_from_slice(row.data()),
                        png::ColorType::Rgb => {
                            let pixels = row.data().as_chunks::<3>().0;
                            image
                                .rgba
                                .extend(pixels.iter().flat_map(|&[r, g, b]| [r, g, b, 255]));
                        }
                        png::ColorType::GrayscaleAlpha => {
                            let pixels = row.data().as_chunks::<2>().0;
                            image
                                .rgba
                                .extend(pixels.iter().flat_map(|&[c, a]| [c, c, c, a]));
                        }
                        _ => image
                            .rgba
                            .extend(row.data().iter().flat_map(|&c| [c, c, c, 255])),
                    }
                }
                Ok(finished(image))
            }
            Kind::Jpeg { reader, image, row } => {
                let line = image.width as usize * 4;
                let rows = (PIXELS_PER_STEP / image.width as usize).max(16);
                let end = (*row + rows).min(image.height as usize);
                image.rgba.resize(end * line, 0);
                let mut session = reader.scanline_output();
                while *row < end {
                    let status = session
                        .read_scanlines(&mut image.rgba[*row * line..], line)
                        .map_err(|error| error.to_string())?;
                    match status {
                        ScanlineReadStatus::RowsProcessed { rows } if rows > 0 => *row += rows,
                        _ => return Err("the image is not complete".into()),
                    }
                }
                Ok(finished(image))
            }
            Kind::Whole(bytes) => Image::from_bytes(bytes)
                .map(Some)
                .map_err(|error| error.to_string()),
        }
    }
}

/// Takes the image out if all of it is there.
fn finished(image: &mut Image) -> Option<Image> {
    let whole = image.width as usize * image.height as usize * 4;
    (image.rgba.len() >= whole).then(|| std::mem::replace(image, empty(0, 0)))
}

fn png(bytes: &[u8]) -> Option<Kind> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes.to_vec()));
    decoder.set_transformations(png::Transformations::EXPAND);
    let reader = Box::new(decoder.read_info().ok()?);
    let info = reader.info();
    let by_rows = !info.interlaced && reader.output_color_type().1 == png::BitDepth::Eight;
    let image = empty(info.width as usize, info.height as usize);
    by_rows.then_some(Kind::Png { reader, image })
}

fn jpeg(bytes: &[u8]) -> Option<Kind> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let source = ZCursor::new(bytes.to_vec());
    let mut reader = Box::new(JpegDecoder::new_with_options(source, options));
    reader.scanline_output().start().ok()?;
    let (width, height) = reader.dimensions()?;
    let image = empty(width, height);
    Some(Kind::Jpeg {
        reader,
        image,
        row: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat};

    /// A picture with something different in every pixel.
    fn picture() -> DynamicImage {
        let pixel = |x: u32, y: u32| {
            image::Rgba([x as u8, y as u8, (x * y / 7) as u8, (255 - x / 4) as u8])
        };
        image::RgbaImage::from_fn(700, 300, pixel).into()
    }

    #[test]
    fn images_come_out_the_same_by_rows_and_in_one_go() {
        let full = picture();
        let png = ImageFormat::Png;
        for (what, picture, format) in [
            ("rgba", full.clone(), png),
            ("rgb", full.to_rgb8().into(), png),
            ("gray", full.to_luma8().into(), png),
            ("gray and alpha", full.to_luma_alpha8().into(), png),
            ("16 bits", full.to_rgba16().into(), png),
            ("jpeg", full.to_rgb8().into(), ImageFormat::Jpeg),
            ("gray jpeg", full.to_luma8().into(), ImageFormat::Jpeg),
        ] {
            let mut file = Cursor::new(Vec::new());
            picture.write_to(&mut file, format).unwrap();
            let bytes = file.into_inner();
            let expected = Image::from_bytes(&bytes).unwrap();
            let mut reader = ImageReader::new(bytes);
            let mut steps = 1;
            let image = loop {
                match reader.step() {
                    Some(image) => break image.unwrap(),
                    None => steps += 1,
                }
            };
            assert_eq!((image.width, image.height), (700, 300), "{what}");
            assert!(image.rgba == expected.rgba, "{what} looks different");
            assert_eq!(steps > 1, what != "16 bits", "{what}");
        }
    }

    #[test]
    fn a_damaged_image_is_an_error_and_not_a_loop() {
        let mut file = Cursor::new(Vec::new());
        picture().write_to(&mut file, ImageFormat::Png).unwrap();
        let mut bytes = file.into_inner();
        bytes.truncate(bytes.len() / 2);
        for bytes in [bytes, b"no image".to_vec()] {
            let mut reader = ImageReader::new(bytes);
            let end = (0..1000).find_map(|_| reader.step());
            assert!(end.expect("it comes to an end").is_err());
        }
    }
}
