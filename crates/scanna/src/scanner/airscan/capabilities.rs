use super::NetworkError;
use crate::scanner::{Control, Source, Values};
use roxmltree::Node;

const INPUTS: [(&str, &str, &str); 3] = [
    ("PlatenInputCaps", "platen", "Flatbed"),
    ("AdfSimplexInputCaps", "adf", "Document feeder"),
    (
        "AdfDuplexInputCaps",
        "duplex",
        "Document feeder (two-sided)",
    ),
];
const COLORS: [(&str, i32); 3] = [("RGB24", 3), ("Grayscale8", 2), ("BlackAndWhite1", 0)];
const FORMATS: [&str; 4] = ["image/jpeg", "image/png", "image/tiff", "image/bmp"];
const STANDARD_DPI: i32 = 300;

pub(super) struct Input {
    pub source: Source,
    pub format: &'static str,
    pub dimensions: Option<(u32, u32)>,
}

fn number(node: Node<'_, '_>, tag: &str) -> Option<u32> {
    node.descendants()
        .find(|n| n.tag_name().name() == tag)?
        .text()?
        .trim()
        .parse()
        .ok()
}

pub(super) fn parse(xml: &str) -> Result<Vec<Input>, NetworkError> {
    let document = roxmltree::Document::parse(xml)?;
    let mut inputs = Vec::new();
    for (tag, id, label) in INPUTS {
        let Some(node) = document
            .descendants()
            .find(|node| node.tag_name().name() == tag)
        else {
            continue;
        };
        let contains = |name: &str, value: &str| {
            node.descendants()
                .any(|n| n.tag_name().name() == name && n.text().is_some_and(|s| s.trim() == value))
        };
        let Some(format) = FORMATS
            .into_iter()
            .find(|f| contains("DocumentFormat", f) || contains("DocumentFormatExt", f))
        else {
            continue;
        };
        let colors: Vec<_> = COLORS
            .into_iter()
            .filter(|(name, _)| contains("ColorMode", name))
            .map(|(_, code)| code)
            .collect();
        let mut dpi: Vec<_> = node
            .descendants()
            .filter(|n| n.tag_name().name() == "DiscreteResolution")
            .filter_map(|n| {
                let x = number(n, "XResolution")?;
                (x > 0 && number(n, "YResolution").is_none_or(|y| x == y))
                    .then_some(i32::try_from(x).ok()?)
            })
            .collect();
        dpi.sort_unstable();
        dpi.dedup();
        let resolution = if !dpi.is_empty() {
            let values = Values::List(dpi);
            Some(Control {
                current: values.nearest(STANDARD_DPI),
                values,
            })
        } else {
            node.descendants()
                .find(|n| n.tag_name().name() == "XResolutionRange")
                .and_then(|n| {
                    let min = i32::try_from(number(n, "Min")?).ok()?;
                    let max = i32::try_from(number(n, "Max")?).ok()?;
                    let step = i32::try_from(number(n, "Step").unwrap_or(1)).ok()?.max(1);
                    if min <= 0 || min > max {
                        return None;
                    }
                    let values = Values::Range { min, max, step };
                    Some(Control {
                        current: values.nearest(STANDARD_DPI),
                        values,
                    })
                })
        };
        let color = colors.first().copied().map(|current| Control {
            current,
            values: Values::List(colors),
        });
        let dimensions = number(node, "MaxWidth")
            .zip(number(node, "MaxHeight"))
            .filter(|&(w, h)| w > 0 && h > 0);
        inputs.push(Input {
            format,
            dimensions,
            source: Source {
                id: id.into(),
                label: label.into(),
                feeder: id != "platen",
                duplex: id == "duplex",
                resolution,
                color,
                brightness: None,
                contrast: None,
            },
        });
    }
    if inputs.is_empty() {
        return Err(NetworkError::Capabilities);
    }
    Ok(inputs)
}

impl Input {
    pub(super) fn settings(&self, request: &crate::ScanRequest) -> Result<String, NetworkError> {
        let feeder = self.source.feeder;
        let input = if feeder { "Feeder" } else { "Platen" };
        if (request.preview && feeder) || request.brightness.is_some() || request.contrast.is_some()
        {
            return Err(NetworkError::Capabilities);
        }
        let mut body = String::from(
            r#"<scan:ScanSettings xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm"><pwg:Version>2.0</pwg:Version>"#,
        );
        let bounds = if let Some(area) = request.area {
            let maximum = self.dimensions.map_or([u32::MAX; 2], |(w, h)| [w, h]);
            Some(
                area.within(maximum, [STANDARD_DPI as f32; 2])
                    .map_err(|_| NetworkError::Capabilities)?,
            )
        } else {
            self.dimensions.map(|(w, h)| [0, 0, w, h])
        };
        if let Some([x, y, w, h]) = bounds {
            body.push_str(&format!("<pwg:ScanRegions><pwg:ScanRegion><pwg:Height>{h}</pwg:Height><pwg:Width>{w}</pwg:Width><pwg:XOffset>{x}</pwg:XOffset><pwg:YOffset>{y}</pwg:YOffset></pwg:ScanRegion></pwg:ScanRegions>"));
        }
        let format = self.format;
        body.push_str(&format!("<pwg:InputSource>{input}</pwg:InputSource><scan:InputSource>{input}</scan:InputSource><pwg:DocumentFormat>{format}</pwg:DocumentFormat><scan:DocumentFormatExt>{format}</scan:DocumentFormatExt>"));
        if let Some(code) = request.color {
            let Some((color, _)) = COLORS.into_iter().find(|(_, id)| *id == code) else {
                return Err(NetworkError::Capabilities);
            };
            if !matches!(&self.source.color,Some(Control{values:Values::List(values),..}) if values.contains(&code))
            {
                return Err(NetworkError::Capabilities);
            }
            body.push_str(&format!("<scan:ColorMode>{color}</scan:ColorMode>"));
        }
        if let Some(dpi) = request.resolution {
            if self
                .source
                .resolution
                .as_ref()
                .is_none_or(|r| r.values.nearest(dpi) != dpi)
            {
                return Err(NetworkError::Capabilities);
            }
            body.push_str(&format!("<scan:XResolution>{dpi}</scan:XResolution><scan:YResolution>{dpi}</scan:YResolution>"));
        }
        if feeder {
            body.push_str(&format!(
                "<scan:Duplex>{}</scan:Duplex>",
                self.source.duplex
            ));
        }
        body.push_str("</scan:ScanSettings>");
        Ok(body)
    }
}
