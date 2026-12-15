//! Advertise compatible settings together and recheck them before creating a job.

mod resolution;
#[cfg(test)]
mod tests;

use super::{
    NetworkError,
    defaults::{COLORS, FORMATS, INPUTS, MAX_NAMED_DEPTH_MODES, REGION_DPI},
};
use crate::scanner::{
    AIRSCAN_GRAY16, AIRSCAN_RGB48, Control, Source, Values, defaults::DOCUMENT_DPI,
};
use resolution::Resolution;
use roxmltree::Node;
use std::collections::BTreeMap;

pub(super) struct Input {
    pub source: Source,
    formats: BTreeMap<Option<i32>, &'static str>,
    minimum: [u32; 2],
    maximum: [u32; 2],
}

fn element<'a, 'input: 'a>(node: Node<'a, 'input>, tag: &str) -> Option<Node<'a, 'input>> {
    node.descendants().find(|n| n.has_tag_name(tag))
}

fn number(node: Node<'_, '_>, tag: &str) -> Option<u32> {
    element(node, tag)?.text()?.trim().parse().ok()
}

fn values<'a, 'input: 'a>(node: Node<'a, 'input>, tag: &'a str) -> impl Iterator<Item = &'a str> {
    node.descendants()
        .filter(move |n| n.has_tag_name(tag))
        .filter_map(|n| n.text().map(str::trim))
}

type Combinations = BTreeMap<Resolution, BTreeMap<Option<i32>, &'static str>>;

fn collect(profile: Node<'_, '_>, modes: &mut Combinations) {
    let formats: Vec<_> = FORMATS
        .into_iter()
        .filter(|format| {
            values(profile, "DocumentFormat")
                .chain(values(profile, "DocumentFormatExt"))
                .any(|value| value.eq_ignore_ascii_case(format))
        })
        .collect();
    let colors = element(profile, "ColorModes").unwrap_or(profile);
    let modes_by_color: Vec<_> = profile
        .descendants()
        .filter(|n| n.has_tag_name("SupportedResolutions"))
        .collect();
    let mut choices: Vec<_> = COLORS
        .into_iter()
        .filter(|(name, _, _)| values(colors, "ColorMode").any(|v| v == *name))
        .map(|(name, code, _)| (Some(name), Some(code)))
        .collect();
    if choices.is_empty() && element(profile, "ColorMode").is_none() {
        choices.push((None, None));
    }
    for (name, code) in choices {
        let Some(format) = formats.iter().copied().find(|format| match code {
            Some(AIRSCAN_RGB48 | AIRSCAN_GRAY16) => matches!(*format, "image/png" | "image/tiff"),
            Some(0) => *format != "image/jpeg",
            _ => true,
        }) else {
            continue;
        };
        // A color-specific block overrides the default block for that mode only.
        let mut blocks: Vec<_> = modes_by_color
            .iter()
            .copied()
            .filter(|n| name.is_some_and(|mode| values(*n, "ColorMode").any(|v| v == mode)))
            .collect();
        if modes_by_color.is_empty() {
            blocks.push(profile);
        } else if blocks.is_empty() {
            blocks.extend(
                modes_by_color
                    .iter()
                    .copied()
                    .filter(|n| element(*n, "ColorMode").is_none()),
            );
        }
        if blocks.is_empty() {
            continue;
        }
        for resolution in Resolution::read(blocks) {
            let entry = modes
                .entry(resolution)
                .or_default()
                .entry(code)
                .or_insert(format);
            let priority = |mime: &str| FORMATS.iter().position(|f| *f == mime);
            if priority(format) < priority(entry) {
                *entry = format;
            }
        }
    }
}

fn bounds(node: Node<'_, '_>, name: &str, fallback: u32) -> Option<u32> {
    if element(node, name).is_some() {
        number(node, name)
    } else {
        Some(fallback)
    }
}

fn append(node: Node<'_, '_>, id: &str, label: &str, inputs: &mut Vec<Input>) -> Option<()> {
    let minimum = [bounds(node, "MinWidth", 0)?, bounds(node, "MinHeight", 0)?];
    let maximum = [
        bounds(node, "MaxWidth", u32::MAX)?,
        bounds(node, "MaxHeight", u32::MAX)?,
    ];
    if maximum.contains(&0) || minimum.iter().zip(maximum).any(|(min, max)| *min > max) {
        return None;
    }
    let mut modes = Combinations::new();
    if element(node, "SettingProfile").is_some() {
        for profile in node
            .descendants()
            .filter(|n| n.has_tag_name("SettingProfile"))
        {
            collect(profile, &mut modes);
        }
    } else {
        collect(node, &mut modes);
    }
    let mut variants: Vec<_> = modes
        .into_iter()
        .map(|(dpi, formats)| (dpi.control(), formats))
        .collect();
    variants.sort_by_key(|(dpi, formats)| {
        let rank = COLORS
            .iter()
            .position(|(_, code, _)| formats.contains_key(&Some(*code)))
            .unwrap_or(COLORS.len());
        (
            rank,
            dpi.as_ref()
                .map_or(u32::MAX, |r| r.current.abs_diff(DOCUMENT_DPI)),
        )
    });
    let multiple = variants.len() > 1;
    let mut seen = std::collections::HashMap::new();
    for (index, (resolution, formats)) in variants.into_iter().enumerate() {
        let offered: Vec<_> = COLORS
            .into_iter()
            .filter(|(_, code, _)| formats.contains_key(&Some(*code)))
            .collect();
        let color = offered.first().map(|(_, current, _)| Control {
            current: *current,
            values: Values::List(offered.iter().map(|(_, code, _)| *code).collect()),
        });
        let mut title = label.to_owned();
        if multiple {
            let input = match id {
                "duplex" => "Duplex",
                "adf" => "Feeder",
                _ => label,
            };
            let mode = if offered.is_empty() {
                "Auto".to_owned()
            } else if offered.len() > MAX_NAMED_DEPTH_MODES
                && offered
                    .iter()
                    .any(|(_, code, _)| matches!(*code, AIRSCAN_GRAY16 | AIRSCAN_RGB48))
            {
                format!("{} modes", offered.len())
            } else {
                offered
                    .iter()
                    .map(|(_, _, title)| *title)
                    .collect::<Vec<_>>()
                    .join("/")
            };
            title = format!("{input} · {mode}");
            if let Some(Control {
                values: Values::List(values),
                ..
            }) = &resolution
                && let [dpi] = values.as_slice()
            {
                title.push_str(&format!(" · {dpi} DPI"));
            }
            let count = seen.entry(title.clone()).or_insert(0);
            *count += 1;
            if *count > 1 {
                title.push_str(&format!(" ({count})"));
            }
        }
        inputs.push(Input {
            formats,
            minimum,
            maximum,
            source: Source {
                id: if index == 0 {
                    id.into()
                } else {
                    format!("{id}-{}", index + 1)
                },
                label: title,
                feeder: id != "platen",
                duplex: id == "duplex",
                resolution,
                color,
                brightness: None,
                contrast: None,
            },
        });
    }
    Some(())
}

pub(super) fn parse(xml: &str) -> Result<Vec<Input>, NetworkError> {
    let document = roxmltree::Document::parse(xml)?;
    let mut inputs = Vec::new();
    for (tag, id, label) in INPUTS {
        if let Some(node) = element(document.root(), tag) {
            append(node, id, label, &mut inputs);
        }
    }
    if inputs.is_empty() {
        return Err(NetworkError::Capabilities);
    }
    Ok(inputs)
}

impl Input {
    pub(super) fn color(&self, request: &crate::ScanRequest) -> Option<i32> {
        request
            .color
            .or_else(|| self.source.color.as_ref().map(|c| c.current))
    }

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
            let maximum = self.maximum;
            if [area.width, area.height]
                .into_iter()
                .zip(maximum)
                .any(|(length, limit)| length == crate::ScanArea::TO_EDGE && limit == u32::MAX)
            {
                return Err(NetworkError::Capabilities);
            }
            Some(
                area.pixels_within(maximum, [REGION_DPI as f32; 2])
                    .map_err(|_| NetworkError::Capabilities)?,
            )
        } else {
            let [w, h] = self.maximum;
            (!self.maximum.contains(&u32::MAX)).then_some([0, 0, w, h])
        };
        if let Some([x, y, w, h]) = bounds {
            if w < self.minimum[0] || h < self.minimum[1] {
                return Err(NetworkError::Capabilities);
            }
            body.push_str(&format!("<pwg:ScanRegions><pwg:ScanRegion><pwg:Height>{h}</pwg:Height><pwg:Width>{w}</pwg:Width><pwg:XOffset>{x}</pwg:XOffset><pwg:YOffset>{y}</pwg:YOffset></pwg:ScanRegion></pwg:ScanRegions>"));
        }
        let code = self.color(request);
        let format = self.formats.get(&code).ok_or(NetworkError::Capabilities)?;
        body.push_str(&format!("<pwg:InputSource>{input}</pwg:InputSource><scan:InputSource>{input}</scan:InputSource><pwg:DocumentFormat>{format}</pwg:DocumentFormat><scan:DocumentFormatExt>{format}</scan:DocumentFormatExt>"));
        if let Some(code) = code {
            let Some((color, _, _)) = COLORS.into_iter().find(|(_, id, _)| *id == code) else {
                return Err(NetworkError::Capabilities);
            };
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
