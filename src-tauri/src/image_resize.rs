//! Resize planning types and pure geometry calculations.

use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType as ImageFilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ExtendedColorType, GenericImageView, ImageDecoder, ImageEncoder};
use tempfile::NamedTempFile;

use crate::image_conversion::{self, ImageConversionError, ImageFormat, MAX_DIMENSION, MAX_PIXELS};
use crate::image_metadata::{
    ImageMetadata, ImageMetadataError, ImageMetadataSummary, apply_metadata, capture_metadata,
};
use crate::progress::{self, Progress};

pub const MAX_RESIZE_WORKING_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResizeMode {
    Fit,
    Crop,
    Stretch,
}

impl ResizeMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "fit" => Some(Self::Fit),
            "crop" => Some(Self::Crop),
            "stretch" => Some(Self::Stretch),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fit => "Fit",
            Self::Crop => "Crop",
            Self::Stretch => "Stretch",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResizeFilter {
    Nearest,
    Triangle,
    CatmullRom,
    Gaussian,
    Lanczos3,
}

impl ResizeFilter {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "nearest" => Some(Self::Nearest),
            "triangle" => Some(Self::Triangle),
            "catmull-rom" => Some(Self::CatmullRom),
            "gaussian" => Some(Self::Gaussian),
            "lanczos3" => Some(Self::Lanczos3),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Nearest => "Nearest",
            Self::Triangle => "Triangle",
            Self::CatmullRom => "Catmull-Rom",
            Self::Gaussian => "Gaussian",
            Self::Lanczos3 => "Lanczos3",
        }
    }

    pub fn image_filter(self) -> ImageFilterType {
        match self {
            Self::Nearest => ImageFilterType::Nearest,
            Self::Triangle => ImageFilterType::Triangle,
            Self::CatmullRom => ImageFilterType::CatmullRom,
            Self::Gaussian => ImageFilterType::Gaussian,
            Self::Lanczos3 => ImageFilterType::Lanczos3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CropAlignment {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl CropAlignment {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "top-left" => Some(Self::TopLeft),
            "top" => Some(Self::Top),
            "top-right" => Some(Self::TopRight),
            "left" => Some(Self::Left),
            "center" => Some(Self::Center),
            "right" => Some(Self::Right),
            "bottom-left" => Some(Self::BottomLeft),
            "bottom" => Some(Self::Bottom),
            "bottom-right" => Some(Self::BottomRight),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::Top => "Top",
            Self::TopRight => "Top right",
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
            Self::BottomLeft => "Bottom left",
            Self::Bottom => "Bottom",
            Self::BottomRight => "Bottom right",
        }
    }

    fn offsets(self, extra_x: u32, extra_y: u32) -> (u32, u32) {
        let x = match self {
            Self::TopLeft | Self::Left | Self::BottomLeft => 0,
            Self::Top | Self::Center | Self::Bottom => extra_x / 2,
            Self::TopRight | Self::Right | Self::BottomRight => extra_x,
        };
        let y = match self {
            Self::TopLeft | Self::Top | Self::TopRight => 0,
            Self::Left | Self::Center | Self::Right => extra_y / 2,
            Self::BottomLeft | Self::Bottom | Self::BottomRight => extra_y,
        };
        (x, y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResizeOptions {
    pub mode: ResizeMode,
    pub filter: ResizeFilter,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub keep_aspect: bool,
    pub crop_alignment: CropAlignment,
}

impl ResizeOptions {
    pub fn new() -> Self {
        Self {
            mode: ResizeMode::Fit,
            filter: ResizeFilter::Lanczos3,
            width: None,
            height: None,
            keep_aspect: true,
            crop_alignment: CropAlignment::Center,
        }
    }
}

impl Default for ResizeOptions {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResizeMemory {
    pub source_bytes: u64,
    pub source_bytes_per_pixel: u64,
    pub orientation_copy_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResizePlan {
    pub mode: ResizeMode,
    pub filter: ResizeFilter,
    pub source_width: u32,
    pub source_height: u32,
    pub target_width: u32,
    pub target_height: u32,
    pub resized_width: u32,
    pub resized_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub crop: Option<CropRect>,
    pub requires_resampling: bool,
    pub estimated_working_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizePlanError {
    MissingDimension,
    ZeroDimension,
    InvalidPercentage { percent: u8 },
    DimensionTooLarge { width: u32, height: u32, max: u32 },
    TooManyPixels { width: u32, height: u32, max: u64 },
    WorkingSetTooLarge { estimated: u64, max: u64 },
    ArithmeticOverflow,
}

impl fmt::Display for ResizePlanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingDimension => write!(formatter, "Enter a width or height."),
            Self::ZeroDimension => write!(formatter, "Width and height must be at least 1 pixel."),
            Self::InvalidPercentage { percent } => {
                write!(
                    formatter,
                    "Resize percentage must be between 1 and 100 (got {percent})."
                )
            }
            Self::DimensionTooLarge { width, height, max } => write!(
                formatter,
                "The requested size {width}×{height} exceeds the {max} px per-side limit."
            ),
            Self::TooManyPixels { width, height, max } => write!(
                formatter,
                "The requested size {width}×{height} exceeds the {} megapixel limit.",
                max / 1_000_000
            ),
            Self::WorkingSetTooLarge { estimated, max } => write!(
                formatter,
                "Resizing needs about {:.0} MB of working memory, above the {:.0} MB limit.",
                *estimated as f64 / (1024.0 * 1024.0),
                *max as f64 / (1024.0 * 1024.0)
            ),
            Self::ArithmeticOverflow => write!(formatter, "Image dimensions are too large."),
        }
    }
}

impl std::error::Error for ResizePlanError {}

/// Calculates percentage-preset dimensions using half-up rounding and a
/// minimum of one pixel.
pub fn percentage_dimensions(
    source_width: u32,
    source_height: u32,
    percent: u8,
) -> Result<(u32, u32), ResizePlanError> {
    if !(1..=100).contains(&percent) {
        return Err(ResizePlanError::InvalidPercentage { percent });
    }
    if source_width == 0 || source_height == 0 {
        return Err(ResizePlanError::ZeroDimension);
    }

    let width = scale_dimension(source_width, u64::from(percent), 100)?;
    let height = scale_dimension(source_height, u64::from(percent), 100)?;
    Ok((width, height))
}

pub fn plan_resize(
    source_width: u32,
    source_height: u32,
    source_bytes_per_pixel: u64,
    options: ResizeOptions,
) -> Result<ResizePlan, ResizePlanError> {
    let source_bytes = checked_pixels(source_width, source_height)?
        .checked_mul(source_bytes_per_pixel)
        .ok_or(ResizePlanError::ArithmeticOverflow)?;
    plan_resize_with_memory(
        source_width,
        source_height,
        ResizeMemory {
            source_bytes,
            source_bytes_per_pixel,
            orientation_copy_bytes: 0,
        },
        options,
    )
}

pub fn plan_resize_with_memory(
    source_width: u32,
    source_height: u32,
    memory: ResizeMemory,
    options: ResizeOptions,
) -> Result<ResizePlan, ResizePlanError> {
    if source_width == 0 || source_height == 0 {
        return Err(ResizePlanError::ZeroDimension);
    }
    if options.width == Some(0) || options.height == Some(0) {
        return Err(ResizePlanError::ZeroDimension);
    }
    if memory.source_bytes_per_pixel == 0 {
        return Err(ResizePlanError::ArithmeticOverflow);
    }

    let (target_width, target_height) = resolve_target(
        source_width,
        source_height,
        options.width,
        options.height,
        options.keep_aspect,
    )?;
    validate_dimensions(target_width, target_height)?;

    let (resized_width, resized_height, output_width, output_height, crop) = match options.mode {
        ResizeMode::Fit => {
            let scale = (f64::from(target_width) / f64::from(source_width))
                .min(f64::from(target_height) / f64::from(source_height));
            let width = rounded_dimension(source_width, scale).min(target_width);
            let height = rounded_dimension(source_height, scale).min(target_height);
            (width, height, width, height, None)
        }
        ResizeMode::Crop => {
            let scale = (f64::from(target_width) / f64::from(source_width))
                .max(f64::from(target_height) / f64::from(source_height));
            let width = ceil_dimension(source_width, scale).max(target_width);
            let height = ceil_dimension(source_height, scale).max(target_height);
            let (x, y) = options
                .crop_alignment
                .offsets(width - target_width, height - target_height);
            (
                width,
                height,
                target_width,
                target_height,
                Some(CropRect {
                    x,
                    y,
                    width: target_width,
                    height: target_height,
                }),
            )
        }
        ResizeMode::Stretch => (
            target_width,
            target_height,
            target_width,
            target_height,
            None,
        ),
    };

    validate_dimensions(resized_width, resized_height)?;
    validate_dimensions(output_width, output_height)?;

    let requires_resampling = resized_width != source_width || resized_height != source_height;
    let output_bytes = checked_pixels(output_width, output_height)?
        .checked_mul(memory.source_bytes_per_pixel)
        .ok_or(ResizePlanError::ArithmeticOverflow)?;
    let resized_bytes = checked_pixels(resized_width, resized_height)?
        .checked_mul(memory.source_bytes_per_pixel)
        .ok_or(ResizePlanError::ArithmeticOverflow)?;
    let filter_working_bytes = if requires_resampling {
        checked_pixels(source_width, resized_height)?
            .checked_mul(16)
            .ok_or(ResizePlanError::ArithmeticOverflow)?
    } else {
        0
    };
    let cropped_copy_bytes = if crop.is_some() { output_bytes } else { 0 };
    let estimated_working_bytes = memory
        .source_bytes
        .checked_add(memory.orientation_copy_bytes)
        .and_then(|value| value.checked_add(filter_working_bytes))
        .and_then(|value| value.checked_add(resized_bytes))
        .and_then(|value| value.checked_add(cropped_copy_bytes))
        .and_then(|value| value.checked_add(output_bytes))
        .and_then(|value| {
            value.checked_add(crate::image_metadata::MAX_PRESERVED_METADATA_BYTES as u64)
        })
        .ok_or(ResizePlanError::ArithmeticOverflow)?;
    if estimated_working_bytes > MAX_RESIZE_WORKING_BYTES {
        return Err(ResizePlanError::WorkingSetTooLarge {
            estimated: estimated_working_bytes,
            max: MAX_RESIZE_WORKING_BYTES,
        });
    }

    Ok(ResizePlan {
        mode: options.mode,
        filter: options.filter,
        source_width,
        source_height,
        target_width,
        target_height,
        resized_width,
        resized_height,
        output_width,
        output_height,
        crop,
        requires_resampling,
        estimated_working_bytes,
    })
}

fn resolve_target(
    source_width: u32,
    source_height: u32,
    width: Option<u32>,
    height: Option<u32>,
    keep_aspect: bool,
) -> Result<(u32, u32), ResizePlanError> {
    match (width, height) {
        (None, None) => Err(ResizePlanError::MissingDimension),
        (Some(width), None) => {
            let height = scale_dimension(source_height, u64::from(width), u64::from(source_width))?;
            Ok((width, height))
        }
        (None, Some(height)) => {
            let width = scale_dimension(source_width, u64::from(height), u64::from(source_height))?;
            Ok((width, height))
        }
        (Some(width), Some(_height)) if keep_aspect => {
            let derived =
                scale_dimension(source_height, u64::from(width), u64::from(source_width))?;
            Ok((width, derived))
        }
        (Some(width), Some(height)) => Ok((width, height)),
    }
}

fn scale_dimension(value: u32, numerator: u64, denominator: u64) -> Result<u32, ResizePlanError> {
    if denominator == 0 {
        return Err(ResizePlanError::ZeroDimension);
    }
    let scaled = u64::from(value)
        .checked_mul(numerator)
        .and_then(|value| value.checked_add(denominator / 2))
        .ok_or(ResizePlanError::ArithmeticOverflow)?
        / denominator;
    Ok(scaled.max(1).min(u64::from(u32::MAX)) as u32)
}

fn rounded_dimension(value: u32, scale: f64) -> u32 {
    (f64::from(value) * scale)
        .round()
        .clamp(1.0, f64::from(u32::MAX)) as u32
}

fn ceil_dimension(value: u32, scale: f64) -> u32 {
    (f64::from(value) * scale)
        .ceil()
        .clamp(1.0, f64::from(u32::MAX)) as u32
}

fn checked_pixels(width: u32, height: u32) -> Result<u64, ResizePlanError> {
    u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(ResizePlanError::ArithmeticOverflow)
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), ResizePlanError> {
    if width == 0 || height == 0 {
        return Err(ResizePlanError::ZeroDimension);
    }
    if width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(ResizePlanError::DimensionTooLarge {
            width,
            height,
            max: MAX_DIMENSION,
        });
    }
    let pixels = checked_pixels(width, height)?;
    if pixels > MAX_PIXELS {
        return Err(ResizePlanError::TooManyPixels {
            width,
            height,
            max: MAX_PIXELS,
        });
    }
    Ok(())
}

pub const JPEG_RESIZE_QUALITY: u8 = 90;
const COPY_CHUNK_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResizeSource {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub effective_width: u32,
    pub effective_height: u32,
    pub bytes: u64,
    pub decoded_bytes: u64,
    pub bytes_per_pixel: u64,
    pub has_alpha: bool,
    pub orientation: u8,
    pub metadata: ImageMetadataSummary,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResizeOutcome {
    pub format: ImageFormat,
    pub source_width: u32,
    pub source_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub output_bytes: u64,
    pub mode: ResizeMode,
    pub filter: ResizeFilter,
    pub orientation_applied: bool,
    pub no_op: bool,
    pub metadata: ImageMetadataSummary,
}

#[derive(Debug)]
pub enum ResizeError {
    Image(ImageConversionError),
    Metadata(ImageMetadataError),
    Plan(ResizePlanError),
    UnsupportedColor { format: ImageFormat },
    Encode { format: ImageFormat, reason: String },
    OutputValidation { path: PathBuf, reason: String },
    OrientationMetadata,
    Cancelled,
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

impl fmt::Display for ResizeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Image(error) => write!(formatter, "{error}"),
            Self::Metadata(error) => write!(formatter, "{error}"),
            Self::Plan(error) => write!(formatter, "{error}"),
            Self::UnsupportedColor { format } => write!(
                formatter,
                "{} output does not support this image's pixel format.",
                format.label()
            ),
            Self::Encode { format, .. } => {
                write!(
                    formatter,
                    "Could not encode the resized {} image.",
                    format.label()
                )
            }
            Self::OutputValidation { path, reason } => write!(
                formatter,
                "The resized image could not be verified, so {} was not written: {reason}",
                file_name(path)
            ),
            Self::OrientationMetadata => {
                write!(
                    formatter,
                    "Could not normalize the EXIF orientation metadata."
                )
            }
            Self::Cancelled => write!(formatter, "Resize cancelled."),
        }
    }
}

impl std::error::Error for ResizeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Image(error) => Some(error),
            Self::Metadata(error) => Some(error),
            Self::Plan(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ImageConversionError> for ResizeError {
    fn from(error: ImageConversionError) -> Self {
        Self::Image(error)
    }
}

impl From<ImageMetadataError> for ResizeError {
    fn from(error: ImageMetadataError) -> Self {
        Self::Metadata(error)
    }
}

impl From<ResizePlanError> for ResizeError {
    fn from(error: ResizePlanError) -> Self {
        Self::Plan(error)
    }
}

impl From<progress::Cancelled> for ResizeError {
    fn from(_: progress::Cancelled) -> Self {
        Self::Cancelled
    }
}

impl progress::OperationError for ResizeError {
    fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
            || matches!(self, Self::Image(ImageConversionError::Cancelled))
    }
}

/// Reads the image header and metadata only; no pixels are decoded.
pub fn inspect_image(input: &Path) -> Result<ResizeSource, ResizeError> {
    let bytes = image_conversion::read_input(input)?;
    let (mut decoder, source) = image_conversion::open_decoder(input, bytes)?;
    let metadata = capture_metadata(&mut decoder, input)?;
    let (effective_width, effective_height) =
        effective_dimensions(source.width, source.height, source.orientation);

    Ok(ResizeSource {
        format: source.format,
        width: source.width,
        height: source.height,
        effective_width,
        effective_height,
        bytes: source.bytes,
        decoded_bytes: decoder.total_bytes(),
        bytes_per_pixel: u64::from(decoder.color_type().bytes_per_pixel()),
        has_alpha: source.has_alpha,
        orientation: source.orientation,
        metadata: metadata.summary(),
    })
}

/// Resizes one image without overwriting an existing destination.
pub fn resize_image(
    input: &Path,
    output: &Path,
    options: ResizeOptions,
) -> Result<ResizeOutcome, ResizeError> {
    resize_image_with_progress(input, output, options, false, &mut ())
}

/// Resizes one image and atomically replaces an existing destination.
///
/// Use only after explicit confirmation in a native save dialog.
pub fn resize_image_with_overwrite(
    input: &Path,
    output: &Path,
    options: ResizeOptions,
) -> Result<ResizeOutcome, ResizeError> {
    resize_image_with_progress(input, output, options, true, &mut ())
}

pub fn resize_image_with_progress(
    input: &Path,
    output: &Path,
    options: ResizeOptions,
    allow_overwrite: bool,
    progress: &mut dyn Progress,
) -> Result<ResizeOutcome, ResizeError> {
    progress.step("reading-image", 0, 0)?;
    let bytes = image_conversion::read_input(input)?;
    let (mut decoder, source) = image_conversion::open_decoder(input, bytes)?;

    progress.step("reading-metadata", 0, 0)?;
    let mut metadata = capture_metadata(&mut decoder, input)?;
    let (source_width, source_height) =
        effective_dimensions(source.width, source.height, source.orientation);
    let source_bytes_per_pixel = u64::from(decoder.color_type().bytes_per_pixel());
    let memory = ResizeMemory {
        source_bytes: decoder.total_bytes(),
        source_bytes_per_pixel,
        orientation_copy_bytes: if source.orientation >= 5 {
            decoder.total_bytes()
        } else {
            0
        },
    };
    let plan = plan_resize_with_memory(source_width, source_height, memory, options)?;
    image_conversion::validate_output(input, output, allow_overwrite)?;

    let orientation = Orientation::from_exif(source.orientation);
    let orientation_applied = source.orientation != 1;
    let metadata_summary = metadata.summary();

    if source.orientation == 1 && !plan.requires_resampling {
        progress.step("saving-image", 0, 0)?;
        copy_safely(input, output, allow_overwrite, progress)?;
        return Ok(ResizeOutcome {
            format: source.format,
            source_width,
            source_height,
            output_width: source_width,
            output_height: source_height,
            output_bytes: source.bytes,
            mode: options.mode,
            filter: options.filter,
            orientation_applied,
            no_op: true,
            metadata: metadata_summary,
        });
    }

    progress.step("decoding", 0, 0)?;
    let mut image = DynamicImage::from_decoder(decoder).map_err(|error| {
        ImageConversionError::InvalidImage {
            path: input.to_path_buf(),
            reason: error.to_string(),
        }
    })?;

    if let Some(orientation) = orientation
        && orientation != Orientation::NoTransforms
    {
        progress.step("orienting", 0, 0)?;
        image.apply_orientation(orientation);
        if metadata.clear_orientation().is_none() {
            return Err(ResizeError::OrientationMetadata);
        }
    }

    if plan.requires_resampling {
        progress.step("resizing", 0, 0)?;
        if source.has_alpha {
            premultiply_alpha(&mut image);
        }

        image = match plan.mode {
            ResizeMode::Crop => {
                let resized = image.resize_exact(
                    plan.resized_width,
                    plan.resized_height,
                    options.filter.image_filter(),
                );
                let crop = plan.crop.expect("crop plan must contain a crop rectangle");
                resized.crop_imm(crop.x, crop.y, crop.width, crop.height)
            }
            ResizeMode::Fit | ResizeMode::Stretch => image.resize_exact(
                plan.output_width,
                plan.output_height,
                options.filter.image_filter(),
            ),
        };

        if source.has_alpha {
            unpremultiply_alpha(&mut image);
        }
    }

    let (output_width, output_height) = image.dimensions();
    if (output_width, output_height) != (plan.output_width, plan.output_height) {
        return Err(ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: format!(
                "planned {}×{}, produced {output_width}×{output_height}",
                plan.output_width, plan.output_height
            ),
        });
    }

    progress.step("encoding", 0, 0)?;
    let encoded = encode(&image, source.format, &metadata)?;
    drop(image);

    progress.step("validating-image", 0, 0)?;
    validate_candidate(
        output,
        &encoded,
        source.format,
        plan.output_width,
        plan.output_height,
        source.has_alpha,
        &metadata,
    )?;

    progress.step("saving-image", 0, 0)?;
    image_conversion::write_safely(output, &encoded, allow_overwrite)?;

    Ok(ResizeOutcome {
        format: source.format,
        source_width,
        source_height,
        output_width: plan.output_width,
        output_height: plan.output_height,
        output_bytes: encoded.len() as u64,
        mode: options.mode,
        filter: options.filter,
        orientation_applied,
        no_op: false,
        metadata: metadata_summary,
    })
}

fn effective_dimensions(width: u32, height: u32, orientation: u8) -> (u32, u32) {
    if orientation >= 5 {
        (height, width)
    } else {
        (width, height)
    }
}

fn premultiply_alpha(image: &mut DynamicImage) {
    match image {
        DynamicImage::ImageRgba8(image) => {
            for pixel in image.as_chunks_mut::<4>().0 {
                let alpha = u32::from(pixel[3]);
                for channel in &mut pixel[..3] {
                    *channel = ((u32::from(*channel) * alpha + 127) / 255) as u8;
                }
            }
        }
        DynamicImage::ImageLumaA8(image) => {
            for pixel in image.as_chunks_mut::<2>().0 {
                let alpha = u32::from(pixel[1]);
                pixel[0] = ((u32::from(pixel[0]) * alpha + 127) / 255) as u8;
            }
        }
        DynamicImage::ImageRgba16(image) => {
            for pixel in image.as_chunks_mut::<4>().0 {
                let alpha = u64::from(pixel[3]);
                for channel in &mut pixel[..3] {
                    *channel = ((u64::from(*channel) * alpha + 32_767) / 65_535) as u16;
                }
            }
        }
        DynamicImage::ImageLumaA16(image) => {
            for pixel in image.as_chunks_mut::<2>().0 {
                let alpha = u64::from(pixel[1]);
                pixel[0] = ((u64::from(pixel[0]) * alpha + 32_767) / 65_535) as u16;
            }
        }
        _ => {}
    }
}

fn unpremultiply_alpha(image: &mut DynamicImage) {
    match image {
        DynamicImage::ImageRgba8(image) => {
            for pixel in image.as_chunks_mut::<4>().0 {
                if let Some(alpha) = std::num::NonZeroU32::new(u32::from(pixel[3])) {
                    let alpha = alpha.get();
                    for channel in &mut pixel[..3] {
                        *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                    }
                } else {
                    pixel[..3].fill(0);
                }
            }
        }
        DynamicImage::ImageLumaA8(image) => {
            for pixel in image.as_chunks_mut::<2>().0 {
                pixel[0] = std::num::NonZeroU32::new(u32::from(pixel[1])).map_or(0, |alpha| {
                    let alpha = alpha.get();
                    ((u32::from(pixel[0]) * 255 + alpha / 2) / alpha).min(255) as u8
                });
            }
        }
        DynamicImage::ImageRgba16(image) => {
            for pixel in image.as_chunks_mut::<4>().0 {
                if let Some(alpha) = std::num::NonZeroU64::new(u64::from(pixel[3])) {
                    let alpha = alpha.get();
                    for channel in &mut pixel[..3] {
                        *channel =
                            ((u64::from(*channel) * 65_535 + alpha / 2) / alpha).min(65_535) as u16;
                    }
                } else {
                    pixel[..3].fill(0);
                }
            }
        }
        DynamicImage::ImageLumaA16(image) => {
            for pixel in image.as_chunks_mut::<2>().0 {
                pixel[0] = std::num::NonZeroU64::new(u64::from(pixel[1])).map_or(0, |alpha| {
                    let alpha = alpha.get();
                    ((u64::from(pixel[0]) * 65_535 + alpha / 2) / alpha).min(65_535) as u16
                });
            }
        }
        _ => {}
    }
}

fn encode(
    image: &DynamicImage,
    format: ImageFormat,
    metadata: &ImageMetadata,
) -> Result<Vec<u8>, ResizeError> {
    let (width, height) = (image.width(), image.height());
    let (data, color) = (image.as_bytes(), image.color().into());
    let mut encoded = Vec::new();
    match format {
        ImageFormat::Png => {
            let mut encoder = PngEncoder::new_with_quality(
                &mut encoded,
                CompressionType::Default,
                FilterType::Adaptive,
            );
            apply_metadata(&mut encoder, metadata)?;
            encoder
                .write_image(data, width, height, color)
                .map_err(|error| ResizeError::Encode {
                    format,
                    reason: error.to_string(),
                })?;
        }
        ImageFormat::Jpeg => {
            if !matches!(color, ExtendedColorType::L8 | ExtendedColorType::Rgb8) {
                return Err(ResizeError::UnsupportedColor { format });
            }
            let mut encoder = JpegEncoder::new_with_quality(&mut encoded, JPEG_RESIZE_QUALITY);
            apply_metadata(&mut encoder, metadata)?;
            encoder
                .write_image(data, width, height, color)
                .map_err(|error| ResizeError::Encode {
                    format,
                    reason: error.to_string(),
                })?;
        }
        ImageFormat::WebP => {
            if !matches!(
                color,
                ExtendedColorType::L8
                    | ExtendedColorType::La8
                    | ExtendedColorType::Rgb8
                    | ExtendedColorType::Rgba8
            ) {
                return Err(ResizeError::UnsupportedColor { format });
            }
            let mut encoder = WebPEncoder::new_lossless(&mut encoded);
            apply_metadata(&mut encoder, metadata)?;
            encoder
                .write_image(data, width, height, color)
                .map_err(|error| ResizeError::Encode {
                    format,
                    reason: error.to_string(),
                })?;
        }
    }
    Ok(encoded)
}

fn validate_candidate(
    output: &Path,
    encoded: &[u8],
    format: ImageFormat,
    width: u32,
    height: u32,
    source_has_alpha: bool,
    metadata: &ImageMetadata,
) -> Result<(), ResizeError> {
    image_conversion::validate_encoded(output, encoded, format, width, height).map_err(
        |error| match error {
            ImageConversionError::OutputValidation { path, reason } => {
                ResizeError::OutputValidation { path, reason }
            }
            other => ResizeError::Image(other),
        },
    )?;

    let mut reader = image::ImageReader::new(io::Cursor::new(encoded))
        .with_guessed_format()
        .map_err(|error| ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: error.to_string(),
        })?;
    reader.limits(image_conversion::decode_limits());
    let mut decoder = reader
        .into_decoder()
        .map_err(|error| ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: error.to_string(),
        })?;

    if source_has_alpha && !decoder.color_type().has_alpha() {
        return Err(ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: "transparency was not preserved".to_string(),
        });
    }

    let icc = decoder
        .icc_profile()
        .map_err(|error| ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: error.to_string(),
        })?;
    let exif = decoder
        .exif_metadata()
        .map_err(|error| ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: error.to_string(),
        })?;
    if icc.as_deref() != metadata.icc.as_deref() {
        return Err(ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: "ICC metadata did not round-trip".to_string(),
        });
    }
    if exif.as_deref() != metadata.exif.as_deref() {
        return Err(ResizeError::OutputValidation {
            path: output.to_path_buf(),
            reason: "EXIF metadata did not round-trip".to_string(),
        });
    }

    Ok(())
}

fn copy_safely(
    input: &Path,
    output: &Path,
    allow_overwrite: bool,
    progress: &mut dyn Progress,
) -> Result<(), ResizeError> {
    let parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let read_error = |source: io::Error| ImageConversionError::InputRead {
        path: input.to_path_buf(),
        source,
    };
    let write_error = |source: io::Error| ImageConversionError::OutputWrite {
        path: output.to_path_buf(),
        source,
    };

    let mut source = fs::File::open(input).map_err(read_error)?;
    let mut temp = NamedTempFile::new_in(parent).map_err(write_error)?;
    let mut buffer = [0u8; COPY_CHUNK_BYTES];
    loop {
        progress.step("copying-image", 0, 0)?;
        let read = source.read(&mut buffer).map_err(read_error)?;
        if read == 0 {
            break;
        }
        temp.write_all(&buffer[..read]).map_err(write_error)?;
    }

    temp.as_file().sync_all().map_err(write_error)?;
    let persisted = if allow_overwrite {
        temp.persist(output)
    } else {
        temp.persist_noclobber(output)
    };
    match persisted {
        Ok(file) => {
            drop(file);
            if let Ok(directory) = fs::File::open(parent) {
                let _ = directory.sync_all();
            }
            Ok(())
        }
        Err(error) if !allow_overwrite && error.error.kind() == io::ErrorKind::AlreadyExists => {
            Err(ResizeError::Image(ImageConversionError::OutputExists {
                path: output.to_path_buf(),
            }))
        }
        Err(error) => Err(ResizeError::Image(write_error(error.error))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::testing::Recorder;
    use crate::test_images::{
        exif_tiff, write_jpeg_image, write_jpeg_with_metadata, write_png, write_png_with_metadata,
        write_webp_with_metadata,
    };
    use image::{GrayAlphaImage, GrayImage, Luma, LumaA, Rgb, RgbImage, Rgba, RgbaImage};
    use tempfile::tempdir;

    fn options(mode: ResizeMode, width: Option<u32>, height: Option<u32>) -> ResizeOptions {
        ResizeOptions {
            mode,
            width,
            height,
            ..ResizeOptions::new()
        }
    }

    #[test]
    fn locked_aspect_derives_the_missing_dimension() {
        let width_only =
            plan_resize(4000, 3000, 4, options(ResizeMode::Fit, Some(2000), None)).unwrap();
        assert_eq!(
            (width_only.target_width, width_only.target_height),
            (2000, 1500)
        );

        let height_only =
            plan_resize(4000, 3000, 4, options(ResizeMode::Fit, None, Some(1500))).unwrap();
        assert_eq!(
            (height_only.target_width, height_only.target_height),
            (2000, 1500)
        );

        let both =
            plan_resize(4000, 3000, 4, options(ResizeMode::Fit, Some(2000), Some(1))).unwrap();
        assert_eq!((both.target_width, both.target_height), (2000, 1500));
    }

    #[test]
    fn unlocked_aspect_keeps_explicit_dimensions_and_derives_single_inputs() {
        let explicit = plan_resize(
            4000,
            3000,
            4,
            ResizeOptions {
                keep_aspect: false,
                ..options(ResizeMode::Stretch, Some(2000), Some(2000))
            },
        )
        .unwrap();
        assert_eq!(
            (explicit.target_width, explicit.target_height),
            (2000, 2000)
        );

        let width_only = plan_resize(
            4000,
            3000,
            4,
            ResizeOptions {
                keep_aspect: false,
                ..options(ResizeMode::Fit, Some(1000), None)
            },
        )
        .unwrap();
        assert_eq!(
            (width_only.target_width, width_only.target_height),
            (1000, 750)
        );

        let height_only = plan_resize(
            4000,
            3000,
            4,
            ResizeOptions {
                keep_aspect: false,
                ..options(ResizeMode::Fit, None, Some(750))
            },
        )
        .unwrap();
        assert_eq!(
            (height_only.target_width, height_only.target_height),
            (1000, 750)
        );
        let width_only = plan_resize(
            4000,
            3000,
            4,
            ResizeOptions {
                keep_aspect: false,
                ..options(ResizeMode::Fit, Some(1000), None)
            },
        )
        .unwrap();
        assert_eq!(
            (width_only.target_width, width_only.target_height),
            (1000, 750)
        );
    }

    #[test]
    fn missing_and_zero_dimensions_are_rejected() {
        assert_eq!(
            plan_resize(100, 100, 4, options(ResizeMode::Fit, None, None)).unwrap_err(),
            ResizePlanError::MissingDimension
        );
        assert_eq!(
            plan_resize(100, 100, 4, options(ResizeMode::Fit, Some(0), None)).unwrap_err(),
            ResizePlanError::ZeroDimension
        );
    }

    #[test]
    fn percentage_presets_round_half_up_and_keep_at_least_one_pixel() {
        assert_eq!(percentage_dimensions(4000, 3000, 25).unwrap(), (1000, 750));
        assert_eq!(percentage_dimensions(4000, 3000, 50).unwrap(), (2000, 1500));
        assert_eq!(percentage_dimensions(4000, 3000, 75).unwrap(), (3000, 2250));
        assert_eq!(percentage_dimensions(3, 1, 25).unwrap(), (1, 1));
        assert_eq!(
            percentage_dimensions(100, 100, 0).unwrap_err(),
            ResizePlanError::InvalidPercentage { percent: 0 }
        );
    }

    #[test]
    fn fit_contains_without_cropping_and_preserves_aspect() {
        let plan = plan_resize(
            4000,
            3000,
            4,
            options(ResizeMode::Fit, Some(1000), Some(1000)),
        )
        .unwrap();
        assert_eq!((plan.output_width, plan.output_height), (1000, 750));
        assert_eq!((plan.resized_width, plan.resized_height), (1000, 750));
        assert!(plan.crop.is_none());

        let portrait = plan_resize(
            3000,
            4000,
            4,
            ResizeOptions {
                keep_aspect: false,
                ..options(ResizeMode::Fit, Some(1000), Some(1000))
            },
        )
        .unwrap();
        assert_eq!((portrait.output_width, portrait.output_height), (750, 1000));
    }

    #[test]
    fn crop_covers_and_uses_every_alignment() {
        let alignments = [
            (CropAlignment::TopLeft, (0, 0)),
            (CropAlignment::Top, (250, 0)),
            (CropAlignment::TopRight, (500, 0)),
            (CropAlignment::Left, (0, 150)),
            (CropAlignment::Center, (250, 150)),
            (CropAlignment::Right, (500, 150)),
            (CropAlignment::BottomLeft, (0, 300)),
            (CropAlignment::Bottom, (250, 300)),
            (CropAlignment::BottomRight, (500, 300)),
        ];
        for (alignment, expected) in alignments {
            assert_eq!(
                alignment.offsets(500, 300),
                expected,
                "alignment {alignment:?}"
            );
        }

        let plan = plan_resize(
            4000,
            3000,
            4,
            ResizeOptions {
                crop_alignment: CropAlignment::Center,
                keep_aspect: false,
                ..options(ResizeMode::Crop, Some(1500), Some(1500))
            },
        )
        .unwrap();
        let crop = plan.crop.unwrap();
        assert_eq!((crop.x, crop.y), (250, 0));
        assert_eq!((crop.width, crop.height), (1500, 1500));
        assert!(plan.resized_width >= 1500);
        assert!(plan.resized_height >= 1500);
        assert_eq!((plan.output_width, plan.output_height), (1500, 1500));
    }

    #[test]
    fn stretch_forces_exact_dimensions() {
        let plan = plan_resize(
            4000,
            3000,
            4,
            ResizeOptions {
                keep_aspect: false,
                ..options(ResizeMode::Stretch, Some(2000), Some(1000))
            },
        )
        .unwrap();
        assert_eq!((plan.output_width, plan.output_height), (2000, 1000));
        assert_eq!((plan.resized_width, plan.resized_height), (2000, 1000));
        assert!(plan.crop.is_none());
    }

    #[test]
    fn reports_resampling_and_working_set() {
        let no_op = plan_resize(
            1000,
            1000,
            4,
            options(ResizeMode::Fit, Some(1000), Some(1000)),
        )
        .unwrap();
        assert!(!no_op.requires_resampling);
        assert!(no_op.estimated_working_bytes < MAX_RESIZE_WORKING_BYTES);

        let resized = plan_resize(
            7000,
            7000,
            4,
            options(ResizeMode::Fit, Some(5250), Some(5250)),
        )
        .unwrap();
        assert!(resized.requires_resampling);
        assert!(resized.estimated_working_bytes > 800 * 1024 * 1024);
    }

    #[test]
    fn rejects_output_and_working_set_limits() {
        assert!(matches!(
            plan_resize(
                100,
                100,
                4,
                options(ResizeMode::Stretch, Some(20_000), Some(100))
            ),
            Err(ResizePlanError::DimensionTooLarge { .. })
        ));
        assert!(matches!(
            plan_resize(
                100,
                100,
                4,
                options(ResizeMode::Stretch, Some(8000), Some(8000))
            ),
            Err(ResizePlanError::TooManyPixels { .. })
        ));
        assert!(matches!(
            plan_resize(
                7000,
                7000,
                4,
                ResizeOptions {
                    keep_aspect: false,
                    ..options(ResizeMode::Fit, Some(7000), Some(6500))
                }
            ),
            Err(ResizePlanError::WorkingSetTooLarge { .. })
        ));
    }

    #[test]
    fn memory_estimate_includes_orientation_and_encoder_allowance() {
        let options = ResizeOptions {
            keep_aspect: false,
            ..options(ResizeMode::Fit, Some(3500), Some(3500))
        };
        let base = plan_resize_with_memory(
            7000,
            7000,
            ResizeMemory {
                source_bytes: 196_000_000,
                source_bytes_per_pixel: 4,
                orientation_copy_bytes: 0,
            },
            options,
        )
        .unwrap();
        let rotated = plan_resize_with_memory(
            7000,
            7000,
            ResizeMemory {
                source_bytes: 196_000_000,
                source_bytes_per_pixel: 4,
                orientation_copy_bytes: 196_000_000,
            },
            options,
        )
        .unwrap();

        assert_eq!(
            rotated.estimated_working_bytes - base.estimated_working_bytes,
            196_000_000
        );
        assert!(base.estimated_working_bytes > 196_000_000 + 3500 * 3500 * 4);
    }

    #[test]
    fn memory_estimate_overflow_is_rejected() {
        let result = plan_resize_with_memory(
            100,
            100,
            ResizeMemory {
                source_bytes: u64::MAX,
                source_bytes_per_pixel: 4,
                orientation_copy_bytes: u64::MAX,
            },
            options(ResizeMode::Fit, Some(50), Some(50)),
        );
        assert_eq!(result.unwrap_err(), ResizePlanError::ArithmeticOverflow);
    }

    #[test]
    fn metadata_cap_is_enforced() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("large-metadata.png");
        let output = dir.path().join("out.png");
        let source = RgbaImage::from_fn(4, 4, |_, _| Rgba([1, 2, 3, 255]));
        let icc = vec![0u8; crate::image_metadata::MAX_PRESERVED_METADATA_BYTES + 1];
        write_png_with_metadata(&input, &source, Some(&icc), None);

        let result = resize_image(
            &input,
            &output,
            resize_options(ResizeMode::Fit, Some(2), Some(2), ResizeFilter::Lanczos3),
        );
        assert!(matches!(
            result,
            Err(ResizeError::Metadata(ImageMetadataError::TooLarge { .. }))
        ));
        assert!(!output.exists());
    }

    #[test]
    fn parses_and_maps_modes_filters_and_alignments() {
        assert_eq!(ResizeMode::parse("fit"), Some(ResizeMode::Fit));
        assert_eq!(ResizeMode::parse("stretch"), Some(ResizeMode::Stretch));
        assert_eq!(
            ResizeFilter::parse("lanczos3"),
            Some(ResizeFilter::Lanczos3)
        );
        assert_eq!(
            ResizeFilter::CatmullRom.image_filter(),
            ImageFilterType::CatmullRom
        );
        assert_eq!(
            CropAlignment::parse("bottom-right"),
            Some(CropAlignment::BottomRight)
        );
    }
    fn resize_options(
        mode: ResizeMode,
        width: Option<u32>,
        height: Option<u32>,
        filter: ResizeFilter,
    ) -> ResizeOptions {
        ResizeOptions {
            filter,
            ..options(mode, width, height)
        }
    }

    fn decode(path: &Path) -> DynamicImage {
        image::open(path).unwrap()
    }

    fn bytes(path: &Path) -> Vec<u8> {
        fs::read(path).unwrap()
    }

    #[test]
    fn every_resampling_filter_resizes_a_png() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.png");
        write_png(&input, 40, 30, false);
        let original = bytes(&input);

        for filter in [
            ResizeFilter::Nearest,
            ResizeFilter::Triangle,
            ResizeFilter::CatmullRom,
            ResizeFilter::Gaussian,
            ResizeFilter::Lanczos3,
        ] {
            let output = dir.path().join(format!("{:?}.png", filter));
            let outcome = resize_image(
                &input,
                &output,
                resize_options(ResizeMode::Fit, Some(20), Some(20), filter),
            )
            .unwrap();
            assert_eq!(outcome.format, ImageFormat::Png);
            assert_eq!((outcome.output_width, outcome.output_height), (20, 15));
            assert_eq!(decode(&output).dimensions(), (20, 15));
        }

        assert_eq!(bytes(&input), original);
    }

    #[test]
    fn all_modes_produce_the_planned_dimensions() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.png");
        write_png(&input, 40, 30, false);

        let fit = dir.path().join("fit.png");
        let fit_outcome = resize_image(
            &input,
            &fit,
            ResizeOptions {
                keep_aspect: false,
                ..resize_options(ResizeMode::Fit, Some(20), Some(20), ResizeFilter::Lanczos3)
            },
        )
        .unwrap();
        assert_eq!(
            (fit_outcome.output_width, fit_outcome.output_height),
            (20, 15)
        );

        let crop = dir.path().join("crop.png");
        let crop_outcome = resize_image(
            &input,
            &crop,
            ResizeOptions {
                keep_aspect: false,
                ..resize_options(ResizeMode::Crop, Some(20), Some(20), ResizeFilter::Lanczos3)
            },
        )
        .unwrap();
        assert_eq!(
            (crop_outcome.output_width, crop_outcome.output_height),
            (20, 20)
        );

        let stretch = dir.path().join("stretch.png");
        let stretch_outcome = resize_image(
            &input,
            &stretch,
            ResizeOptions {
                keep_aspect: false,
                ..resize_options(
                    ResizeMode::Stretch,
                    Some(20),
                    Some(20),
                    ResizeFilter::Lanczos3,
                )
            },
        )
        .unwrap();
        assert_eq!(
            (stretch_outcome.output_width, stretch_outcome.output_height),
            (20, 20)
        );
    }

    #[test]
    fn every_crop_alignment_produces_the_target_size() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.png");
        write_png(&input, 40, 30, false);
        let alignments = [
            CropAlignment::TopLeft,
            CropAlignment::Top,
            CropAlignment::TopRight,
            CropAlignment::Left,
            CropAlignment::Center,
            CropAlignment::Right,
            CropAlignment::BottomLeft,
            CropAlignment::Bottom,
            CropAlignment::BottomRight,
        ];

        for alignment in alignments {
            let output = dir.path().join(format!("{:?}.png", alignment));
            let outcome = resize_image(
                &input,
                &output,
                ResizeOptions {
                    keep_aspect: false,
                    crop_alignment: alignment,
                    ..resize_options(ResizeMode::Crop, Some(20), Some(20), ResizeFilter::Lanczos3)
                },
            )
            .unwrap();
            assert_eq!((outcome.output_width, outcome.output_height), (20, 20));
            assert_eq!(decode(&output).dimensions(), (20, 20));
        }
    }

    #[test]
    fn transparent_rgba_and_la_edges_do_not_bleed_color() {
        let dir = tempdir().unwrap();

        let rgba_input = dir.path().join("rgba.png");
        let mut rgba_source = RgbaImage::new(2, 1);
        rgba_source.put_pixel(0, 0, Rgba([255, 0, 0, 0]));
        rgba_source.put_pixel(1, 0, Rgba([0, 0, 255, 255]));
        rgba_source
            .save_with_format(&rgba_input, image::ImageFormat::Png)
            .unwrap();
        let rgba_output = dir.path().join("rgba-out.png");
        resize_image(
            &rgba_input,
            &rgba_output,
            ResizeOptions {
                keep_aspect: false,
                filter: ResizeFilter::Triangle,
                ..resize_options(ResizeMode::Fit, Some(1), Some(1), ResizeFilter::Triangle)
            },
        )
        .unwrap();
        let rgba = decode(&rgba_output).into_rgba8();
        let pixel = rgba.get_pixel(0, 0);
        assert!(pixel[0] < 10, "red halo: {pixel:?}");
        assert!(pixel[2] > 240, "blue lost: {pixel:?}");
        assert!((100..=155).contains(&pixel[3]), "alpha: {pixel:?}");

        let la_input = dir.path().join("la.png");
        let mut la_source = GrayAlphaImage::new(2, 1);
        la_source.put_pixel(0, 0, LumaA([255, 0]));
        la_source.put_pixel(1, 0, LumaA([0, 255]));
        la_source
            .save_with_format(&la_input, image::ImageFormat::Png)
            .unwrap();
        let la_output = dir.path().join("la-out.png");
        resize_image(
            &la_input,
            &la_output,
            ResizeOptions {
                keep_aspect: false,
                filter: ResizeFilter::Triangle,
                ..resize_options(ResizeMode::Fit, Some(1), Some(1), ResizeFilter::Triangle)
            },
        )
        .unwrap();
        let la = decode(&la_output).into_luma_alpha8();
        let pixel = la.get_pixel(0, 0);
        assert!(pixel[0] < 10, "luma halo: {pixel:?}");
        assert!((100..=155).contains(&pixel[1]), "alpha: {pixel:?}");
    }

    #[test]
    fn resizes_jpeg_and_webp_preserving_format() {
        let dir = tempdir().unwrap();
        let jpeg = dir.path().join("source.jpg");
        let jpeg_source = RgbImage::from_fn(40, 30, |x, y| Rgb([(x * 6) as u8, (y * 8) as u8, 90]));
        write_jpeg_image(&jpeg, &jpeg_source, 90, None);
        let jpeg_out = dir.path().join("out.jpg");
        let jpeg_outcome = resize_image(
            &jpeg,
            &jpeg_out,
            resize_options(ResizeMode::Fit, Some(20), Some(20), ResizeFilter::Lanczos3),
        )
        .unwrap();
        assert_eq!(jpeg_outcome.format, ImageFormat::Jpeg);
        assert_eq!(
            (jpeg_outcome.output_width, jpeg_outcome.output_height),
            (20, 15)
        );
        assert_eq!(decode(&jpeg_out).dimensions(), (20, 15));

        let webp = dir.path().join("source.webp");
        let webp_source =
            RgbaImage::from_fn(40, 30, |x, y| Rgba([(x * 6) as u8, (y * 8) as u8, 90, 255]));
        write_webp_with_metadata(&webp, &webp_source, None, None);
        let webp_out = dir.path().join("out.webp");
        let webp_outcome = resize_image(
            &webp,
            &webp_out,
            resize_options(ResizeMode::Fit, Some(20), Some(20), ResizeFilter::Lanczos3),
        )
        .unwrap();
        assert_eq!(webp_outcome.format, ImageFormat::WebP);
        assert_eq!(
            (webp_outcome.output_width, webp_outcome.output_height),
            (20, 15)
        );
        assert_eq!(decode(&webp_out).dimensions(), (20, 15));
    }

    #[test]
    fn resizes_grayscale_and_16_bit_png() {
        let dir = tempdir().unwrap();
        let gray = dir.path().join("gray.png");
        GrayImage::from_fn(32, 24, |x, y| Luma([(x + y) as u8]))
            .save_with_format(&gray, image::ImageFormat::Png)
            .unwrap();
        let gray_out = dir.path().join("gray-out.png");
        resize_image(
            &gray,
            &gray_out,
            ResizeOptions {
                keep_aspect: false,
                ..resize_options(ResizeMode::Fit, Some(16), Some(16), ResizeFilter::Lanczos3)
            },
        )
        .unwrap();
        assert_eq!(decode(&gray_out).dimensions(), (16, 12));

        let deep = dir.path().join("deep.png");
        image::ImageBuffer::from_fn(32, 24, |x, y| {
            image::Rgba([(x as u16) * 1000, (y as u16) * 1000, 30000, 65535])
        })
        .save_with_format(&deep, image::ImageFormat::Png)
        .unwrap();
        let deep_out = dir.path().join("deep-out.png");
        resize_image(
            &deep,
            &deep_out,
            ResizeOptions {
                keep_aspect: false,
                ..resize_options(ResizeMode::Fit, Some(16), Some(16), ResizeFilter::Lanczos3)
            },
        )
        .unwrap();
        assert_eq!(decode(&deep_out).into_rgba16().dimensions(), (16, 12));
    }

    #[test]
    fn applies_every_exif_orientation_and_clears_the_tag() {
        let dir = tempdir().unwrap();
        let source = RgbImage::from_fn(20, 10, |x, y| Rgb([(x * 10) as u8, (y * 20) as u8, 90]));

        for orientation in 1..=8u16 {
            let input = dir.path().join(format!("o{orientation}.jpg"));
            write_jpeg_image(&input, &source, 90, Some(orientation));
            let output = dir.path().join(format!("o{orientation}-out.jpg"));
            let outcome = resize_image(
                &input,
                &output,
                ResizeOptions {
                    keep_aspect: false,
                    ..resize_options(ResizeMode::Fit, Some(10), Some(10), ResizeFilter::Lanczos3)
                },
            )
            .unwrap();
            let expected = if orientation >= 5 { (5, 10) } else { (10, 5) };
            assert_eq!(
                (outcome.output_width, outcome.output_height),
                expected,
                "orientation {orientation}"
            );
            let inspected = inspect_image(&output).unwrap();
            assert_eq!(inspected.orientation, 1, "orientation {orientation}");
            assert_eq!(decode(&output).dimensions(), expected);
        }
    }

    #[test]
    fn preserves_icc_and_exif_for_all_formats() {
        let dir = tempdir().unwrap();
        let icc = b"quicklet-resize-icc".to_vec();
        let exif = exif_tiff(1);
        let rgba = RgbaImage::from_fn(16, 12, |x, y| {
            Rgba([(x * 10) as u8, (y * 10) as u8, 90, 255])
        });
        let rgb = RgbImage::from_fn(16, 12, |x, y| Rgb([(x * 10) as u8, (y * 10) as u8, 90]));

        let png = dir.path().join("meta.png");
        write_png_with_metadata(&png, &rgba, Some(&icc), Some(&exif));
        let png_out = dir.path().join("meta-out.png");
        resize_image(
            &png,
            &png_out,
            resize_options(ResizeMode::Fit, Some(8), Some(8), ResizeFilter::Lanczos3),
        )
        .unwrap();
        assert_metadata(&png_out, &icc, &exif);

        let jpeg = dir.path().join("meta.jpg");
        write_jpeg_with_metadata(&jpeg, &rgb, 90, Some(&icc), Some(&exif));
        let jpeg_out = dir.path().join("meta-out.jpg");
        resize_image(
            &jpeg,
            &jpeg_out,
            resize_options(ResizeMode::Fit, Some(8), Some(8), ResizeFilter::Lanczos3),
        )
        .unwrap();
        assert_metadata(&jpeg_out, &icc, &exif);

        let webp = dir.path().join("meta.webp");
        write_webp_with_metadata(&webp, &rgba, Some(&icc), Some(&exif));
        let webp_out = dir.path().join("meta-out.webp");
        resize_image(
            &webp,
            &webp_out,
            resize_options(ResizeMode::Fit, Some(8), Some(8), ResizeFilter::Lanczos3),
        )
        .unwrap();
        assert_metadata(&webp_out, &icc, &exif);
    }

    fn assert_metadata(path: &Path, icc: &[u8], exif: &[u8]) {
        let reader = image::ImageReader::new(io::Cursor::new(bytes(path)))
            .with_guessed_format()
            .unwrap();
        let mut decoder = reader.into_decoder().unwrap();
        assert_eq!(decoder.icc_profile().unwrap().as_deref(), Some(icc));
        assert_eq!(decoder.exif_metadata().unwrap().as_deref(), Some(exif));
    }

    #[test]
    fn no_op_copies_exact_bytes() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.jpg");
        write_jpeg_image(
            &input,
            &RgbImage::from_pixel(20, 10, Rgb([1, 2, 3])),
            90,
            None,
        );
        let original = bytes(&input);
        let output = dir.path().join("out.jpg");

        let outcome = resize_image(
            &input,
            &output,
            resize_options(ResizeMode::Fit, Some(20), Some(10), ResizeFilter::Lanczos3),
        )
        .unwrap();

        assert!(outcome.no_op);
        assert_eq!(bytes(&output), original);
    }

    #[test]
    fn rejects_unsafe_targets_before_publication() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.png");
        write_png(&input, 40, 30, false);
        let output = dir.path().join("out.png");

        let result = resize_image(
            &input,
            &output,
            ResizeOptions {
                keep_aspect: false,
                ..resize_options(
                    ResizeMode::Stretch,
                    Some(20_000),
                    Some(100),
                    ResizeFilter::Lanczos3,
                )
            },
        );
        assert!(matches!(
            result,
            Err(ResizeError::Plan(ResizePlanError::DimensionTooLarge { .. }))
        ));
        assert!(!output.exists());
    }

    #[test]
    fn cancellation_leaves_no_output_or_temp_files() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.png");
        let output = dir.path().join("out.png");
        write_png(&input, 40, 30, false);

        for cancel_at in 0..7 {
            let result = resize_image_with_progress(
                &input,
                &output,
                resize_options(ResizeMode::Fit, Some(20), Some(20), ResizeFilter::Lanczos3),
                false,
                &mut Recorder::cancelling_at(cancel_at),
            );
            assert!(
                matches!(result, Err(ResizeError::Cancelled)),
                "step {cancel_at}"
            );
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn no_op_copy_cancellation_leaves_no_output() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.png");
        let output = dir.path().join("out.png");
        write_png(&input, 40, 30, false);

        for cancel_at in 0..4 {
            let result = resize_image_with_progress(
                &input,
                &output,
                resize_options(ResizeMode::Fit, Some(40), Some(30), ResizeFilter::Lanczos3),
                false,
                &mut Recorder::cancelling_at(cancel_at),
            );
            assert!(
                matches!(result, Err(ResizeError::Cancelled)),
                "step {cancel_at}"
            );
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn cancellation_at_orientation_stage_leaves_no_output() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("oriented.jpg");
        let output = dir.path().join("out.jpg");
        let source = RgbImage::from_fn(20, 10, |x, y| Rgb([(x * 10) as u8, (y * 20) as u8, 90]));
        write_jpeg_image(&input, &source, 90, Some(6));

        for cancel_at in 0..8 {
            let result = resize_image_with_progress(
                &input,
                &output,
                ResizeOptions {
                    keep_aspect: false,
                    ..resize_options(ResizeMode::Fit, Some(10), Some(10), ResizeFilter::Lanczos3)
                },
                false,
                &mut Recorder::cancelling_at(cancel_at),
            );
            assert!(
                matches!(result, Err(ResizeError::Cancelled)),
                "step {cancel_at}"
            );
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }
    #[test]
    fn existing_output_is_protected_unless_overwrite_is_allowed() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("source.png");
        let output = dir.path().join("out.png");
        write_png(&input, 40, 30, false);
        fs::write(&output, b"existing").unwrap();

        let result = resize_image(
            &input,
            &output,
            resize_options(ResizeMode::Fit, Some(20), Some(20), ResizeFilter::Lanczos3),
        );
        assert!(matches!(
            result,
            Err(ResizeError::Image(
                ImageConversionError::OutputExists { .. }
            ))
        ));
        assert_eq!(bytes(&output), b"existing");

        resize_image_with_overwrite(
            &input,
            &output,
            resize_options(ResizeMode::Fit, Some(20), Some(20), ResizeFilter::Lanczos3),
        )
        .unwrap();
        assert_ne!(bytes(&output), b"existing");
    }
}
