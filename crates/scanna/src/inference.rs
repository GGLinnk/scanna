//! Local image inference for trusted ONNX models with one floating-point image input.

mod worker;
pub use worker::{ModelWorker, WorkerError};

use crate::Page;
use image::DynamicImage;
use image::imageops::FilterType;
use rten::{Dimension, Model, NodeId, Value};
use rten_tensor::{Layout as TensorLayout, prelude::*};
use std::path::Path;

const MAX_PIXELS: usize = 16 * 1024 * 1024;

/// Axis order of a single image tensor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Layout {
    /// Infer the channel axis from a fixed channel count.
    #[default]
    Auto,
    /// Channels, height and width.
    ChannelsFirst,
    /// Height, width and channels.
    ChannelsLast,
}

/// Pixel mapping before inference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Normalization {
    /// Scale pixel values to zero through one.
    #[default]
    Unit,
    /// Scale pixel values to minus one through one.
    Signed,
    /// Preserve eight-bit values as floating point numbers.
    Raw,
    /// Normalize RGB pixels using the ImageNet means and standard deviations.
    ImageNet,
}

/// Single-image inference settings.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ImageInput {
    /// Requested axis order.
    pub layout: Layout,
    /// Pixel mapping for the chosen model.
    pub normalization: Normalization,
    /// Optional input tensor name.
    pub input_name: Option<String>,
    /// Optional output tensor to fetch instead of every output.
    pub output_name: Option<String>,
    /// Width and height for dynamic spatial dimensions.
    pub size: Option<[u32; 2]>,
}

/// A bounded sample of a tensor, in logical storage order.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TensorSummary {
    /// Tensor name supplied by the model.
    pub name: String,
    /// Length of each output axis.
    pub shape: Vec<usize>,
    /// Total element count before limiting the sample.
    pub count: usize,
    /// First numeric elements up to the requested limit.
    pub values: Vec<f64>,
}

/// Model loading, image conversion and execution errors.
#[derive(Debug, thiserror::Error)]
pub enum InferenceError {
    /// An isolated local model worker failed.
    #[error(transparent)]
    Worker(#[from] WorkerError),
    /// An ONNX model could not be loaded.
    #[error("Could not load the image model")]
    Model(#[from] rten::LoadError),
    /// The page could not be rendered.
    #[error("Could not render the input page")]
    Image(#[from] crate::DocumentError),
    /// An input or output name was absent or ambiguous.
    #[error("Choose a model with a single image input and a valid output name")]
    Name,
    /// Model dimensions are invalid or exceed the supported image size.
    #[error("Expected a grayscale or RGB image with three or four axes and at most 16 megapixels")]
    Shape,
    /// The model produces a non-tensor output.
    #[error("Only numeric tensor outputs are supported")]
    Type,
    /// The inference engine could not execute the graph.
    #[error("Image model execution failed")]
    Execution(#[from] rten::RunError),
}

/// A local model loaded once for use on multiple pages.
pub struct ImageModel(Model);

impl ImageModel {
    /// Opens a trusted local model without a download or a worker executable.
    ///
    /// # Errors
    ///
    /// Unsupported operators and invalid model data prevent loading.
    pub fn open(path: &Path) -> Result<Self, InferenceError> {
        Ok(Self(Model::load_file(path)?))
    }

    /// Analyzes a file with the registered [ModelWorker] or the in-process engine.
    ///
    /// The worker receives only the active view, its model path and input settings.
    ///
    /// # Errors
    ///
    /// Model, rendering and process failures prevent evaluation.
    pub fn analyze_file(
        path: &Path,
        page: &Page,
        options: &ImageInput,
        limit: usize,
    ) -> Result<Vec<TensorSummary>, InferenceError> {
        if ModelWorker::enabled() {
            Ok(ModelWorker::analyze(
                path,
                &page.active_view().render()?,
                options,
                limit,
            )?)
        } else {
            Self::open(path)?.analyze(page, options, limit)
        }
    }

    /// Runs on the active crop and returns bounded numeric samples for each output.
    ///
    /// # Errors
    ///
    /// Invalid image shapes, incompatible nodes and evaluation failures return an error.
    pub fn analyze(
        &self,
        page: &Page,
        options: &ImageInput,
        limit: usize,
    ) -> Result<Vec<TensorSummary>, InferenceError> {
        self.analyze_image(page.active_view().render()?, options, limit)
    }

    fn analyze_image(
        &self,
        image: DynamicImage,
        options: &ImageInput,
        limit: usize,
    ) -> Result<Vec<TensorSummary>, InferenceError> {
        let model = &self.0;
        let &[node] = model.input_ids() else {
            return Err(InferenceError::Name);
        };
        let name = |node: NodeId| {
            model
                .node_info(node)
                .and_then(|n| n.name())
                .unwrap_or_default()
        };
        if options
            .input_name
            .as_deref()
            .is_some_and(|s| s != name(node))
        {
            return Err(InferenceError::Name);
        }
        let outputs: Vec<_> = model
            .output_ids()
            .iter()
            .copied()
            .filter(|id| {
                options
                    .output_name
                    .as_deref()
                    .is_none_or(|s| s == name(*id))
            })
            .collect();
        if outputs.is_empty() {
            return Err(InferenceError::Name);
        }
        let shape = model.input_shape(0).ok_or(InferenceError::Shape)?;
        let tensor = options.tensor(&shape, image)?;
        let results = model.run(vec![(node, tensor.into())], &outputs, None)?;
        outputs
            .into_iter()
            .zip(results)
            .map(|(id, value)| {
                let (shape, values) = match value {
                    Value::FloatTensor(t) => (
                        t.shape().to_vec(),
                        t.iter().take(limit).map(|v| f64::from(*v)).collect(),
                    ),
                    Value::Int32Tensor(t) => (
                        t.shape().to_vec(),
                        t.iter().take(limit).map(|v| f64::from(*v)).collect(),
                    ),
                    Value::Int8Tensor(t) => (
                        t.shape().to_vec(),
                        t.iter().take(limit).map(|v| f64::from(*v)).collect(),
                    ),
                    Value::UInt8Tensor(t) => (
                        t.shape().to_vec(),
                        t.iter().take(limit).map(|v| f64::from(*v)).collect(),
                    ),
                    _ => return Err(InferenceError::Type),
                };
                Ok(TensorSummary {
                    name: name(id).to_owned(),
                    count: shape.iter().product(),
                    shape,
                    values,
                })
            })
            .collect()
    }
}

impl ImageInput {
    fn tensor(&self, shape: &[Dimension], image: DynamicImage) -> Result<Value, InferenceError> {
        use Dimension::Fixed;
        let axes = match shape {
            [Fixed(1) | Dimension::Symbolic(_), axes @ ..] if axes.len() == 3 => axes,
            [_, _, _] => shape,
            _ => return Err(InferenceError::Shape),
        };
        let first = match self.layout {
            Layout::Auto if matches!(axes[0], Fixed(1 | 3)) => true,
            Layout::Auto if matches!(axes[2], Fixed(1 | 3)) => false,
            Layout::Auto => return Err(InferenceError::Shape),
            Layout::ChannelsFirst => true,
            Layout::ChannelsLast => false,
        };
        let (c, h, w) = if first { (0, 1, 2) } else { (2, 0, 1) };
        let axis = |index: usize, fallback| match axes[index] {
            Fixed(n) => n,
            _ => fallback,
        };
        let [width, height] = self.size.unwrap_or_else(|| [image.width(), image.height()]);
        let (width, height, channels) = (
            axis(w, width as usize),
            axis(h, height as usize),
            axis(c, 3),
        );
        if !matches!(channels, 1 | 3)
            || width == 0
            || height == 0
            || width.saturating_mul(height) > MAX_PIXELS
            || (channels == 1 && self.normalization == Normalization::ImageNet)
        {
            return Err(InferenceError::Shape);
        }
        let image = image.resize_exact(width as u32, height as u32, FilterType::Triangle);
        let pixels = if channels == 1 {
            image.into_luma8().into_raw()
        } else {
            image.into_rgb8().into_raw()
        };
        let mut data = vec![0_f32; pixels.len()];
        for (i, pixel) in pixels.into_iter().enumerate() {
            let channel = i % channels;
            let position = if first {
                channel * width * height + i / channels
            } else {
                i
            };
            let value = f32::from(pixel);
            data[position] = match self.normalization {
                Normalization::Raw => value,
                Normalization::Unit => value / 255.,
                Normalization::Signed => value / 127.5 - 1.,
                Normalization::ImageNet => {
                    (value / 255. - [0.485, 0.456, 0.406][channel]) / [0.229, 0.224, 0.225][channel]
                }
            };
        }
        let mut dimensions = if first {
            vec![channels, height, width]
        } else {
            vec![height, width, channels]
        };
        if shape.len() == 4 {
            dimensions.insert(0, 1);
        }
        Value::from_shape(dimensions, data).map_err(|_| InferenceError::Shape)
    }
}
