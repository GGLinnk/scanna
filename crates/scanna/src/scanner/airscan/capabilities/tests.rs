use super::{Input, parse};
use crate::{ScanArea, Scanner, scanner::Values};

fn modes(xml: &str) -> Vec<Input> {
    parse(&format!(
        "<PlatenInputCaps><SettingProfiles>{xml}</SettingProfiles></PlatenInputCaps>"
    ))
    .unwrap()
}

fn mode(color: &str, dpi: u32, format: &str) -> String {
    format!(
        "<SettingProfile><ColorModes><ColorMode>{color}</ColorMode></ColorModes>
        <DocumentFormats><DocumentFormatExt>{format}</DocumentFormatExt></DocumentFormats>
        <SupportedResolutions><DiscreteResolutions><DiscreteResolution>
        <XResolution>{dpi}</XResolution><YResolution>{dpi}</YResolution>
        </DiscreteResolution></DiscreteResolutions></SupportedResolutions></SettingProfile>"
    )
}

#[test]
fn format_choice_stays_with_its_profile_in_either_discovery_order() {
    let photo = mode("RGB24", 300, "image/jpeg");
    let gray = mode("Grayscale8", 600, "image/tiff");
    let mono = mode("BlackAndWhite1", 600, "image/png");
    let device = Scanner::airscan("http://127.0.0.1").unwrap();
    for profiles in [
        format!("{photo}{mono}{gray}"),
        format!("{gray}{mono}{photo}{gray}"),
    ] {
        let inputs = modes(&profiles);
        let sources: Vec<_> = inputs.iter().map(|input| input.source.clone()).collect();
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].id, "platen");
        assert_eq!(sources[1].id, "platen-2");
        assert_eq!(device.source_index(&sources, None, None, None), Some(0));
        assert_eq!(device.source_index(&sources, Some("adf"), None, None), None);
        assert_eq!(
            device.source_index(&sources, Some("platen"), Some(600), Some(3)),
            None
        );
        assert_eq!(
            device.source_index(&sources, Some("platen-2"), Some(300), Some(3)),
            None
        );
        for (code, dpi, format) in [
            (3, 300, "image/jpeg"),
            (2, 600, "image/tiff"),
            (0, 600, "image/png"),
        ] {
            let index = device
                .source_index(&sources, Some("platen"), Some(dpi), Some(code))
                .unwrap();
            let input = &inputs[index];
            let mut request = input
                .source
                .request(&device, input.source.defaults(), false)
                .unwrap();
            request.color = Some(code);
            let settings = input.settings(&request).unwrap();
            assert!(settings.contains(&format!(
                "<pwg:DocumentFormat>{format}</pwg:DocumentFormat>"
            )));
            assert!(settings.contains(&format!("<scan:XResolution>{dpi}</scan:XResolution>")));
            request.resolution = Some(150);
            assert!(input.settings(&request).is_err());
        }
    }
}

#[test]
fn a_color_specific_resolution_replaces_only_its_default() {
    let inputs = modes("<SettingProfile>
        <ColorModes><ColorMode>RGB24</ColorMode><ColorMode>Grayscale8</ColorMode></ColorModes>
        <DocumentFormat>image/PNG</DocumentFormat>
        <SupportedResolutions><DiscreteResolution><XResolution>150</XResolution></DiscreteResolution></SupportedResolutions>
        <SupportedResolutions><ColorMode>Grayscale8</ColorMode>
        <DiscreteResolution><XResolution>600</XResolution></DiscreteResolution>
        <DiscreteResolution><XResolution>150</XResolution><YResolution>300</YResolution></DiscreteResolution>
        </SupportedResolutions></SettingProfile>");
    assert_eq!(inputs.len(), 2);
    assert_eq!(
        inputs[0].source.defaults(),
        [Some(150), Some(3), None, None]
    );
    assert_eq!(
        inputs[1].source.defaults(),
        [Some(600), Some(2), None, None]
    );
    let scanner = Scanner::airscan("https://scanner.local").unwrap();
    let preview = inputs[1]
        .source
        .request(&scanner, inputs[1].source.defaults(), true)
        .unwrap();
    assert_eq!(preview.resolution, Some(600));
    assert!(inputs[1].settings(&preview).unwrap().contains("Grayscale8"));
}

#[test]
fn unequal_horizontal_and_vertical_increments_only_offer_shared_ticks() {
    let xml = "<SettingProfile><DocumentFormat>image/tiff</DocumentFormat>
        <SupportedResolutions><ResolutionRange>
        <XResolutionRange><Min>100</Min><Max>1000</Max><Step>50</Step></XResolutionRange>
        <YResolutionRange><Min>120</Min><Max>899</Max><Step>60</Step></YResolutionRange>
        </ResolutionRange></SupportedResolutions></SettingProfile>";
    let input = modes(xml).remove(0);
    let control = input.source.resolution.unwrap();
    assert_eq!(control.current, 300);
    assert!(matches!(
        control.values,
        Values::Range {
            min: 300,
            max: 600,
            step: 300
        }
    ));
    for invalid in [
        xml.replace("120", "121"),
        xml.replace(">60<", ">0<"),
        xml.replace("1000", "92"),
    ] {
        assert!(parse(&format!("<PlatenInputCaps>{invalid}</PlatenInputCaps>")).is_err());
    }
}

#[test]
fn unsupported_combinations_and_impossible_bounds_cannot_start_a_job() {
    let good = mode("Grayscale8", 300, "image/png");
    let invalid = format!(
        "{}{}",
        mode("RGB24", 600, "application/pdf"),
        mode("Unknown", 300, "image/tiff")
    );
    let xml = |profiles: &str| {
        format!(
            "<PlatenInputCaps><MinWidth>120</MinWidth><MaxWidth>600</MaxWidth><MinHeight>60</MinHeight><MaxHeight>300</MaxHeight>{profiles}</PlatenInputCaps>"
        )
    };
    assert!(parse(&xml(&invalid)).is_err());
    assert!(parse(&xml(&good).replace("120", "601")).is_err());
    let inputs = parse(&xml(&format!("{good}{invalid}"))).unwrap();
    assert_eq!(inputs.len(), 1);
    let input = &inputs[0];
    let scanner = Scanner::airscan("https://scanner.local").unwrap();
    let mut request = input
        .source
        .request(&scanner, input.source.defaults(), false)
        .unwrap();
    for (width, height, supported) in [
        (10.16, 5.08, true),
        (10., 5.08, false),
        (10.16, 5., false),
        (51., 25.4, false),
    ] {
        request.area = Some(ScanArea {
            left: 0.,
            top: 0.,
            width,
            height,
        });
        assert_eq!(input.settings(&request).is_ok(), supported);
    }
    request.area = None;
    request.color = Some(3);
    assert!(input.settings(&request).is_err());
}

#[test]
fn open_scan_dimensions_use_current_escl_maxima_and_keep_minimums() {
    let profile = mode("Grayscale8", 300, "image/png");
    let xml = format!(
        "<PlatenInputCaps><MaxWidth>600</MaxWidth><MinWidth>120</MinWidth><MaxHeight>300</MaxHeight>{profile}</PlatenInputCaps>"
    );
    let scanner = Scanner::airscan("https://scanner.local").unwrap();
    let inputs = parse(&xml).unwrap();
    let input = &inputs[0];
    let mut request = input
        .source
        .request(&scanner, input.source.defaults(), false)
        .unwrap();
    let mut area = ScanArea {
        left: 12.7,
        top: 6.35,
        ..ScanArea::FULL
    };
    request.area = Some(area);
    let body = input.settings(&request).unwrap();
    for tag in [
        "<pwg:XOffset>150",
        "<pwg:YOffset>75",
        "<pwg:Width>450",
        "<pwg:Height>225",
    ] {
        assert!(body.contains(tag), "{body}");
    }
    let unknown = parse(&xml.replace("<MaxWidth>600</MaxWidth>", "")).unwrap();
    assert!(unknown[0].settings(&request).is_err());
    area.width = 25.4;
    request.area = Some(area);
    let job = unknown[0].settings(&request).unwrap();
    assert!(job.contains("<pwg:Width>300") && job.contains("<pwg:Height>225"));
    area.left = 47.;
    area.width = ScanArea::TO_EDGE;
    request.area = Some(area);
    assert!(input.settings(&request).is_err());
}
