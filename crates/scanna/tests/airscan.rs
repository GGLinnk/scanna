use scanna::{ScanPreview, Scanner, scanner};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
};

const CAPS: &str = r#"<scan:ScannerCapabilities xmlns:scan="urn:scanner" xmlns:pwg="urn:pwg">
<scan:Adf><scan:AdfDuplexInputCaps>
<scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3508</scan:MaxHeight>
<scan:DiscreteResolution><scan:XResolution>300</scan:XResolution><scan:YResolution>300</scan:YResolution></scan:DiscreteResolution>
<scan:ColorMode>RGB24</scan:ColorMode><pwg:DocumentFormat>image/png</pwg:DocumentFormat>
</scan:AdfDuplexInputCaps></scan:Adf></scan:ScannerCapabilities>"#;

#[test]
fn simulated_duplex_job_preserves_front_and_back_then_releases_device() {
    simulate(None, 2);
}

#[test]
fn duplex_limit_deletes_the_job_without_requesting_another_sheet() {
    simulate(Some(2), 2);
}

#[test]
fn a_missing_back_side_is_reported_without_discarding_the_front() {
    simulate(None, 1);
}

fn simulate(limit: Option<u32>, faces: u32) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let device = Scanner::airscan(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let server = std::thread::spawn(move || {
        let delete = 3 + faces + u32::from(limit.is_none());
        for step in 0..=delete {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let header = String::from_utf8(request).unwrap().to_lowercase();
            let size = header
                .lines()
                .find_map(|s| s.strip_prefix("content-length: "))
                .unwrap_or("0")
                .parse()
                .unwrap();
            let mut body = vec![0; size];
            stream.read_exact(&mut body).unwrap();
            let (method, status, payload) = match step {
                0 | 1 => (
                    "get /escl/scannercapabilities",
                    "200 OK",
                    CAPS.as_bytes().to_vec(),
                ),
                2 => {
                    let xml = String::from_utf8(body).unwrap();
                    assert!(xml.contains("<pwg:Width>600</pwg:Width>"));
                    assert!(xml.contains("<pwg:Height>300</pwg:Height>"));
                    assert!(xml.contains("<pwg:XOffset>150</pwg:XOffset>"));
                    assert!(xml.contains("<pwg:YOffset>300</pwg:YOffset>"));
                    assert!(xml.contains("<scan:Duplex>true</scan:Duplex>"));
                    assert!(xml.contains("<scan:XResolution>300</scan:XResolution>"));
                    (
                        "post /escl/scanjobs",
                        "201 Created\r\nLocation: /eSCL/ScanJobs/7",
                        vec![],
                    )
                }
                index if index < 3 + faces => {
                    let mut pixels = std::io::Cursor::new(Vec::new());
                    image::RgbImage::new(step, 10)
                        .write_to(&mut pixels, image::ImageFormat::Png)
                        .unwrap();
                    (
                        "get /escl/scanjobs/7/nextdocument",
                        "200 OK",
                        pixels.into_inner(),
                    )
                }
                index if index < delete => {
                    ("get /escl/scanjobs/7/nextdocument", "404 Not Found", vec![])
                }
                _ => ("delete /escl/scanjobs/7", "204 No Content", vec![]),
            };
            assert!(header.starts_with(method), "{header}");
            write!(
                stream,
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                payload.len()
            )
            .unwrap();
            stream.write_all(&payload).unwrap();
        }
    });
    let source = scanner::sources(&device).unwrap().remove(0);
    assert!(source.feeder && source.duplex);
    let mut request = source.request(&device, source.defaults(), false).unwrap();
    request.page_limit = limit;
    request.area = Some(scanna::ScanArea {
        left: 12.7,
        top: 25.4,
        width: 50.8,
        height: 25.4,
    });
    let result = scanner::acquire(request, Arc::default(), ScanPreview::new(|_| {})).unwrap();
    if faces == 1 {
        assert!(matches!(
            result.issue,
            Some(scanna::ScannerError::IncompleteDuplex)
        ));
    } else {
        assert!(result.issue.is_none(), "{:?}", result.issue);
    }
    assert_eq!(
        result
            .batch
            .pages
            .iter()
            .map(|p| p.dimensions())
            .collect::<Vec<_>>(),
        &[[3, 10], [4, 10]][..faces as usize]
    );
    server.join().unwrap();
}
