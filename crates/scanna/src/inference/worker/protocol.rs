use super::{WorkerError, defaults};
use crate::{
    LocalOcr, TextLayer,
    document::ModelPair,
    inference::{ImageInput, ImageModel, TensorSummary},
};
use image::{DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Seek, Write},
    path::PathBuf,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) enum Request {
    Validate(ModelPair),
    Read(ModelPair),
    Analyze {
        path: PathBuf,
        input: ImageInput,
        limit: usize,
    },
}

#[derive(Serialize, Deserialize)]
pub(super) enum Reply {
    Ready,
    Text(TextLayer),
    Tensors(Vec<TensorSummary>),
    Failed(String),
}

impl Request {
    pub fn send(
        &self,
        image: Option<&DynamicImage>,
        mut output: impl Write + Seek,
    ) -> Result<(), WorkerError> {
        let header = serde_json::to_vec(self).map_err(|_| WorkerError::Protocol)?;
        if header.len() > defaults::HEADER_BYTES {
            return Err(WorkerError::Limit);
        }
        output.write_all(&(header.len() as u32).to_le_bytes())?;
        output.write_all(&header)?;
        if let Some(image) = image {
            let start = output.stream_position()?;
            image.write_to(&mut output, ImageFormat::Png)?;
            if output.stream_position()?.saturating_sub(start) > defaults::IMAGE_BYTES {
                return Err(WorkerError::Limit);
            }
        }
        Ok(())
    }

    pub fn receive(mut input: impl Read) -> Result<Reply, WorkerError> {
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let size = u32::from_le_bytes(size) as usize;
        if size > defaults::HEADER_BYTES {
            return Err(WorkerError::Limit);
        }
        let mut header = vec![0; size];
        input.read_exact(&mut header)?;
        let request: Self = serde_json::from_slice(&header).map_err(|_| WorkerError::Protocol)?;
        let reader = |pair: ModelPair| {
            let [d, r] = pair.load()?;
            LocalOcr::from_models(d, r)
        };
        match request {
            Self::Validate(pair) => {
                reader(pair).map_err(failure)?;
                Ok(Reply::Ready)
            }
            Self::Read(pair) => {
                let pixels = image(input)?;
                let text = reader(pair)
                    .and_then(|engine| engine.read_image(pixels))
                    .map_err(failure)?;
                Ok(Reply::Text(text))
            }
            Self::Analyze {
                path,
                input: options,
                limit,
            } => {
                let pixels = image(input)?;
                let model = ImageModel::open(&path).map_err(failure)?;
                let values = model
                    .analyze_image(pixels, &options, limit)
                    .map_err(failure)?;
                Ok(Reply::Tensors(values))
            }
        }
    }
}

fn failure(error: impl std::fmt::Display) -> WorkerError {
    WorkerError::Model(error.to_string())
}

fn image(reader: impl Read) -> Result<DynamicImage, WorkerError> {
    let mut data = Vec::new();
    reader
        .take(defaults::IMAGE_BYTES + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > defaults::IMAGE_BYTES {
        return Err(WorkerError::Limit);
    }
    Ok(image::load_from_memory_with_format(
        &data,
        ImageFormat::Png,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn malformed_headers_cannot_request_a_large_allocation() {
        for input in [
            u32::MAX.to_le_bytes().to_vec(),
            vec![2, 0, 0, 0, 123, 125],
            vec![1],
        ] {
            assert!(Request::receive(input.as_slice()).is_err());
        }
    }

    #[test]
    fn only_rendered_pixels_reach_the_worker() {
        let source = image::RgbImage::from_fn(80, 60, |x, _| {
            image::Rgb(if x < 40 { [200, 150, 100] } else { [1, 2, 3] })
        });
        let mut page =
            crate::Page::from_image(source.into(), String::from("private title")).unwrap();
        assert!(page.set_crop([0., 0., 0.5, 1.]));
        page.rotate(true);
        let mut bytes = Cursor::new(Vec::new());
        Request::Analyze {
            path: "model.onnx".into(),
            input: ImageInput::default(),
            limit: 1,
        }
        .send(Some(&page.render().unwrap()), &mut bytes)
        .unwrap();
        let data = bytes.into_inner();
        let size = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
        let pixels = image(&data[4 + size..]).unwrap().into_rgb8();
        assert_eq!(pixels.dimensions(), (60, 40));
        assert!(pixels.pixels().all(|pixel| pixel.0 == [200, 150, 100]));
        assert!(!data.windows(13).any(|s| s == b"private title"));
    }
}
