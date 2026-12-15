//! A loopback service with incompatible color profiles and four faces in one TIFF.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::mpsc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const CAPS: &str = r#"<scan:ScannerCapabilities xmlns:scan="urn:scanner" xmlns:pwg="urn:pwg">
  <scan:Adf><scan:AdfDuplexInputCaps><scan:SettingProfiles>
    <scan:SettingProfile>
      <scan:ColorModes><scan:ColorMode>RGB24</scan:ColorMode></scan:ColorModes>
      <pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat>
      <scan:SupportedResolutions><scan:DiscreteResolution>
        <scan:XResolution>300</scan:XResolution><scan:YResolution>300</scan:YResolution>
      </scan:DiscreteResolution></scan:SupportedResolutions>
    </scan:SettingProfile>
    <scan:SettingProfile>
      <scan:ColorModes><scan:ColorMode>Grayscale8</scan:ColorMode></scan:ColorModes>
      <scan:DocumentFormatExt>image/tiff</scan:DocumentFormatExt>
      <scan:SupportedResolutions><scan:DiscreteResolution>
        <scan:XResolution>600</scan:XResolution><scan:YResolution>600</scan:YResolution>
      </scan:DiscreteResolution></scan:SupportedResolutions>
    </scan:SettingProfile>
    <scan:SettingProfile>
      <scan:ColorModes><scan:ColorMode>Grayscale16</scan:ColorMode></scan:ColorModes>
      <pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat>
      <scan:DocumentFormatExt>image/tiff</scan:DocumentFormatExt>
      <scan:SupportedResolutions><scan:DiscreteResolution>
        <scan:XResolution>450</scan:XResolution><scan:YResolution>450</scan:YResolution>
      </scan:DiscreteResolution></scan:SupportedResolutions>
    </scan:SettingProfile>
  </scan:SettingProfiles></scan:AdfDuplexInputCaps></scan:Adf>
</scan:ScannerCapabilities>"#;

fn sheets(depth: u16) -> Vec<u8> {
    let source = image::load_from_memory(include_bytes!(
        "../../../../crates/scanna/assets/sample.png"
    ))
    .unwrap()
    .to_luma8();
    let pages: Vec<_> = (1..=4)
        .map(|face| {
            let mut pixels = source.clone();
            for x in 0..face {
                pixels.put_pixel(x, 0, image::Luma([face as u8]));
            }
            let image = if depth == 16 {
                let mut gray = image::DynamicImage::ImageLuma8(pixels).into_luma16();
                gray.put_pixel(0, 0, image::Luma([face as u16 * 257 + 17]));
                image::DynamicImage::ImageLuma16(gray)
            } else {
                image::DynamicImage::ImageLuma8(pixels)
            };
            scanna::Page::from_image(image, "Sheet".into()).unwrap()
        })
        .collect();
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("stack.tiff");
    scanna::ExportFormat::Tiff.write_new(&pages, &file).unwrap();
    std::fs::read(file).unwrap()
}

fn reply(listener: &TcpListener, expected: &str, status: &str, data: &[u8], depth: Option<u16>) {
    let start = Instant::now();
    let mut stream = loop {
        match listener.accept() {
            Ok((socket, _)) => break socket,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    start.elapsed() < Duration::from_secs(30),
                    "Waiting for {expected}"
                );
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("Local scanner listener failed {error}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert!(line.starts_with(expected), "{line}");
    let mut size = 0;
    loop {
        line.clear();
        assert!(reader.read_line(&mut line).unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        if let Some(length) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            size = length.trim().parse().unwrap();
        }
    }
    if expected.starts_with("POST") {
        let mut body = vec![0; size];
        reader.read_exact(&mut body).unwrap();
        let body = String::from_utf8(body).unwrap();
        let (mode, dpi) = match depth {
            Some(16) => ("Grayscale16", 450),
            Some(8) => ("Grayscale8", 600),
            _ => panic!("Unexpected scan request"),
        };
        for field in [
            format!("<scan:ColorMode>{mode}<"),
            "<pwg:DocumentFormat>image/tiff<".to_owned(),
            "<scan:DocumentFormatExt>image/tiff<".to_owned(),
            format!("<scan:XResolution>{dpi}<"),
            format!("<scan:YResolution>{dpi}<"),
            "<scan:Duplex>true<".to_owned(),
        ] {
            assert!(body.contains(&field), "{body}");
        }
    }
    write!(
        stream,
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        data.len()
    )
    .unwrap();
    stream.write_all(data).unwrap();
}

pub fn start(depth: Option<u16>, change_resolution: bool) -> (String, JoinHandle<()>) {
    serve(depth, change_resolution, None)
}

/// Return the four sides, then wait for the caller before ending the feeder job.
pub fn paused() -> (String, JoinHandle<()>, mpsc::Sender<()>) {
    let (release, wait) = mpsc::channel();
    let (endpoint, server) = serve(Some(8), false, Some(wait));
    (endpoint, server, release)
}

fn serve(
    depth: Option<u16>,
    change_resolution: bool,
    pause: Option<mpsc::Receiver<()>>,
) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let reply = |listener: &TcpListener, expected: &str, status: &str, data: &[u8]| {
            reply(listener, expected, status, data, depth);
        };
        let capabilities = |xml: &str| {
            reply(
                &listener,
                "GET /eSCL/ScannerCapabilities ",
                "200 OK",
                xml.as_bytes(),
            )
        };
        capabilities(CAPS);
        let Some(depth) = depth else { return };
        if change_resolution {
            let updated = CAPS.replace(">600<", ">550<");
            assert_ne!(updated, CAPS);
            capabilities(&updated);
            // The original mode returns on the next explicit refresh.
            capabilities(CAPS);
        }
        // Every transfer rechecks the device before creating a job.
        capabilities(CAPS);
        reply(
            &listener,
            "POST /eSCL/ScanJobs ",
            "201 Created\r\nLocation: /eSCL/ScanJobs/35",
            &[],
        );
        reply(
            &listener,
            "GET /eSCL/ScanJobs/35/NextDocument ",
            "200 OK",
            &sheets(depth),
        );
        if let Some(wait) = pause {
            wait.recv_timeout(Duration::from_secs(20)).unwrap();
        }
        reply(
            &listener,
            "GET /eSCL/ScanJobs/35/NextDocument ",
            "404 Not Found",
            &[],
        );
        reply(
            &listener,
            "DELETE /eSCL/ScanJobs/35 ",
            "204 No Content",
            &[],
        );
    });
    (endpoint, server)
}

pub fn check(pages: &[scanna::Page], depth: u16) {
    assert_eq!(pages.len(), 4);
    for (index, page) in pages.iter().enumerate() {
        let front = index % 2 == 0;
        assert_eq!(
            page.sheet_side(),
            Some(if front {
                scanna::SheetSide::Front
            } else {
                scanna::SheetSide::Back
            })
        );
        let dpi = if depth == 16 { 450. } else { 600. };
        assert_eq!(page.dpi(), Some([dpi; 2]));
        assert_eq!(page.bits_per_channel(), depth);
        let raster = page.render().unwrap();
        let pixels = raster.to_luma8();
        let (x, y) = if front {
            (0, 0)
        } else {
            (pixels.width() - 1, pixels.height() - 1)
        };
        assert_eq!(pixels.get_pixel(x, y)[0], index as u8 + 1);
        if depth == 16 {
            assert_eq!(
                raster.as_luma16().unwrap()[(x, y)][0],
                (index as u16 + 1) * 257 + 17
            );
        }
    }
}
