//! Shared ICC/EXIF capture and re-embedding for image operations.

use std::fmt;
use std::path::{Path, PathBuf};

use image::metadata::Orientation;
use image::{ImageDecoder, ImageEncoder};

pub const MAX_PRESERVED_METADATA_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageMetadata {
    pub icc: Option<Vec<u8>>,
    pub exif: Option<Vec<u8>>,
    pub has_xmp: bool,
    pub has_iptc: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageMetadataSummary {
    pub has_icc: bool,
    pub has_exif: bool,
    pub has_xmp: bool,
    pub has_iptc: bool,
    pub preserved_bytes: usize,
}

impl ImageMetadata {
    pub fn summary(&self) -> ImageMetadataSummary {
        ImageMetadataSummary {
            has_icc: self.icc.is_some(),
            has_exif: self.exif.is_some(),
            has_xmp: self.has_xmp,
            has_iptc: self.has_iptc,
            preserved_bytes: self.icc.as_ref().map_or(0, Vec::len)
                + self.exif.as_ref().map_or(0, Vec::len),
        }
    }

    /// Clears the EXIF orientation after it has been applied to pixels.
    pub fn clear_orientation(&mut self) -> Option<Orientation> {
        let exif = self.exif.as_mut()?;
        Orientation::remove_from_exif_chunk(exif)
    }
}

#[derive(Debug)]
pub enum ImageMetadataError {
    Read { path: PathBuf, reason: String },
    TooLarge { bytes: usize, max: usize },
    Write { reason: String },
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

impl fmt::Display for ImageMetadataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, .. } => {
                write!(
                    formatter,
                    "Could not read metadata from {}.",
                    file_name(path)
                )
            }
            Self::TooLarge { bytes, max } => write!(
                formatter,
                "ICC and EXIF metadata is too large to preserve ({:.1} MB; limit {:.1} MB).",
                *bytes as f64 / (1024.0 * 1024.0),
                *max as f64 / (1024.0 * 1024.0)
            ),
            Self::Write { .. } => write!(formatter, "Could not write image metadata."),
        }
    }
}

impl std::error::Error for ImageMetadataError {}

pub fn capture_metadata<D: ImageDecoder>(
    decoder: &mut D,
    path: &Path,
) -> Result<ImageMetadata, ImageMetadataError> {
    let icc = decoder
        .icc_profile()
        .map_err(|error| ImageMetadataError::Read {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
    let exif = decoder
        .exif_metadata()
        .map_err(|error| ImageMetadataError::Read {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;

    let preserved_bytes = icc.as_ref().map_or(0, Vec::len) + exif.as_ref().map_or(0, Vec::len);
    if preserved_bytes > MAX_PRESERVED_METADATA_BYTES {
        return Err(ImageMetadataError::TooLarge {
            bytes: preserved_bytes,
            max: MAX_PRESERVED_METADATA_BYTES,
        });
    }

    let has_xmp = decoder.xmp_metadata().ok().flatten().is_some();
    let has_iptc = decoder.iptc_metadata().ok().flatten().is_some();

    Ok(ImageMetadata {
        icc,
        exif,
        has_xmp,
        has_iptc,
    })
}

pub fn apply_metadata<E: ImageEncoder>(
    encoder: &mut E,
    metadata: &ImageMetadata,
) -> Result<(), ImageMetadataError> {
    if let Some(icc) = &metadata.icc {
        encoder
            .set_icc_profile(icc.clone())
            .map_err(|error| ImageMetadataError::Write {
                reason: error.to_string(),
            })?;
    }
    if let Some(exif) = &metadata.exif {
        encoder
            .set_exif_metadata(exif.clone())
            .map_err(|error| ImageMetadataError::Write {
                reason: error.to_string(),
            })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_images::exif_tiff;

    #[test]
    fn clears_only_the_exif_orientation() {
        let exif = exif_tiff(6);
        let mut metadata = ImageMetadata {
            exif: Some(exif.clone()),
            ..ImageMetadata::default()
        };

        assert_eq!(metadata.clear_orientation(), Some(Orientation::Rotate90));
        assert_eq!(
            Orientation::from_exif_chunk(metadata.exif.as_deref().unwrap()),
            Some(Orientation::NoTransforms)
        );
        assert_eq!(metadata.exif.as_deref().unwrap().len(), exif.len());
        assert_eq!(
            metadata.clear_orientation(),
            Some(Orientation::NoTransforms)
        );
    }
}
