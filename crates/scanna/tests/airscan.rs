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
    simulate(None, 2, scanna::DuplexBack::AsScanned);
}

#[test]
fn duplex_limit_deletes_the_job_without_requesting_another_sheet() {
    simulate(Some(2), 2, scanna::DuplexBack::AsScanned);
}

#[test]
fn a_missing_back_side_is_reported_without_discarding_the_front() {
    simulate(None, 1, scanna::DuplexBack::AsScanned);
}

#[test]
fn the_received_back_turns_before_the_airscan_callback_and_the_next_front_stays_upright() {
    simulate(Some(4), 4, scanna::DuplexBack::Rotate180);
}

#[test]
fn streamed_network_jobs_count_owned_sides_at_the_limit_and_after_an_incomplete_pair() {
    deliver(Some(2), 2, scanna::DuplexBack::Rotate180, true);
    deliver(None, 1, scanna::DuplexBack::AsScanned, true);
}

fn simulate(limit: Option<u32>, faces: u32, back: scanna::DuplexBack) {
    deliver(limit, faces, back, false);
}

fn deliver(limit: Option<u32>, faces: u32, back: scanna::DuplexBack, streaming: bool) {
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
                    let mut image = image::RgbImage::new(step, 10);
                    image.put_pixel(0, 0, image::Rgb([step as u8, 0, 0]));
                    image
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
    let (sender, received) = std::sync::mpsc::channel();
    let preview = ScanPreview::new(|_| {}).on_page(move |page| sender.send(page.clone()).unwrap());
    let (pages, issue) = if streaming {
        let mut pages = Vec::new();
        let profile = scanna::ScanProfile {
            request: Some(request),
            ..Default::default()
        };
        let report = profile
            .acquire_with_pages(back, Arc::default(), preview, |number, page| {
                assert_eq!(number, pages.len() + 1);
                pages.push(page);
            })
            .unwrap();
        assert_eq!(report.delivered, faces as usize);
        assert!(report.failures.is_empty() && !report.canceled);
        (pages, report.issue)
    } else {
        let report = if back == scanna::DuplexBack::AsScanned {
            scanner::acquire(request, Arc::default(), preview).unwrap()
        } else {
            scanna::ScanProfile {
                request: Some(request),
                ..Default::default()
            }
            .acquire_with_back_side(back, Arc::default(), preview)
            .unwrap()
        };
        (report.batch.pages, report.issue)
    };
    for (index, page) in pages.iter().enumerate() {
        assert!(received.try_recv().unwrap().same_view(page));
        let image = page.render().unwrap().to_rgb8();
        let marker = if index % 2 == 1 && back == scanna::DuplexBack::Rotate180 {
            image.get_pixel(image.width() - 1, image.height() - 1)
        } else {
            image.get_pixel(0, 0)
        };
        assert_eq!(marker.0, [index as u8 + 3, 0, 0]);
    }
    assert!(received.try_recv().is_err());
    if faces == 1 {
        assert!(matches!(
            issue,
            Some(scanna::ScannerError::IncompleteDuplex)
        ));
    } else {
        assert!(issue.is_none(), "{issue:?}");
    }
    assert_eq!(
        pages.iter().map(|p| p.dimensions()).collect::<Vec<_>>(),
        &[[3, 10], [4, 10], [5, 10], [6, 10]][..faces as usize]
    );
    server.join().unwrap();
}

mod waiting {
    use super::*;
    use scanna::scanner::NetworkError;
    use std::{
        net::TcpStream,
        sync::atomic::{AtomicBool, Ordering},
        time::{Duration, Instant},
    };

    const NEXT: &str = "GET /eSCL/ScanJobs/8/NextDocument ";
    const RELEASE: &str = "DELETE /eSCL/ScanJobs/8 ";

    fn accept(listener: &TcpListener, expected: &str) -> TcpStream {
        let start = Instant::now();
        let mut stream = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        start.elapsed() < Duration::from_secs(8),
                        "Timed out on {expected}"
                    );
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("Local scanner listener failed {error}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut header = Vec::new();
        let mut byte = [0];
        while !header.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            header.push(byte[0]);
        }
        let header = String::from_utf8(header).unwrap();
        assert!(header.starts_with(expected), "{header}");
        let size = header
            .to_lowercase()
            .lines()
            .find_map(|s| s.strip_prefix("content-length: ").map(str::to_owned))
            .unwrap_or_default()
            .parse()
            .unwrap_or(0);
        stream.read_exact(&mut vec![0; size]).unwrap();
        stream
    }

    fn send(mut stream: TcpStream, status: &str, data: &[u8]) {
        write!(
            stream,
            "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            data.len()
        )
        .unwrap();
        stream.write_all(data).unwrap();
    }

    fn serve(
        after_front: impl FnOnce(&TcpListener) + Send + 'static,
    ) -> (scanna::ScanRequest, std::thread::JoinHandle<()>) {
        serve_document(include_bytes!("../assets/sample.png").to_vec(), after_front)
    }

    fn serve_document(
        first: Vec<u8>,
        after_first: impl FnOnce(&TcpListener) + Send + 'static,
    ) -> (scanna::ScanRequest, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let device =
            Scanner::airscan(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let server = std::thread::spawn(move || {
            let capabilities =
                if matches!(image::guess_format(&first), Ok(image::ImageFormat::Tiff)) {
                    CAPS.replace("image/png", "image/tiff")
                } else {
                    CAPS.to_owned()
                };
            for _ in 0..2 {
                send(
                    accept(&listener, "GET /eSCL/ScannerCapabilities "),
                    "200 OK",
                    capabilities.as_bytes(),
                );
            }
            send(
                accept(&listener, "POST /eSCL/ScanJobs "),
                "201 Created\r\nLocation: /eSCL/ScanJobs/8",
                &[],
            );
            send(accept(&listener, NEXT), "200 OK", &first);
            after_first(&listener);
        });
        let source = scanner::sources(&device).unwrap().remove(0);
        let mut request = source.request(&device, source.defaults(), false).unwrap();
        request.page_limit = Some(2);
        (request, server)
    }

    #[test]
    fn a_reduced_back_stops_the_feeder_without_losing_either_face() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let device =
            Scanner::airscan(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let server = std::thread::spawn(move || {
            let xml = CAPS.replace("RGB24", "RGB48");
            for _ in 0..2 {
                send(
                    accept(&listener, "GET /eSCL/ScannerCapabilities "),
                    "200 OK",
                    xml.as_bytes(),
                );
            }
            send(
                accept(&listener, "POST /eSCL/ScanJobs "),
                "201 Created\r\nLocation: /eSCL/ScanJobs/8",
                &[],
            );
            let mut first = std::io::Cursor::new(Vec::new());
            let pixels =
                image::ImageBuffer::from_pixel(5, 3, image::Rgb([0x1042_u16, 0x9107, 0xfebe]));
            image::DynamicImage::ImageRgb16(pixels)
                .write_to(&mut first, image::ImageFormat::Png)
                .unwrap();
            send(accept(&listener, NEXT), "200 OK", first.get_ref());
            let mut back = std::io::Cursor::new(Vec::new());
            image::DynamicImage::new_rgb8(5, 3)
                .write_to(&mut back, image::ImageFormat::Png)
                .unwrap();
            send(accept(&listener, NEXT), "200 OK", back.get_ref());
            send(accept(&listener, RELEASE), "204 No Content", &[]);
        });
        let source = scanner::sources(&device).unwrap().remove(0);
        let request = source.request(&device, source.defaults(), false).unwrap();
        assert_eq!(request.color, Some(scanner::AIRSCAN_RGB48));
        let result = scanner::acquire(request, Arc::default(), ScanPreview::new(|_| {})).unwrap();
        server.join().unwrap();
        let Some(scanna::ScannerError::Network(NetworkError::Decode(details))) = result.issue
        else {
            panic!("Expected an explicit change of precision")
        };
        assert!(details.to_string().contains("Page 2 arrived as 8-bit"));
        assert!(!result.canceled && result.batch.failures.is_empty());
        let pages = result.batch.pages;
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].sheet_side(), Some(scanna::SheetSide::Front));
        assert_eq!(pages[1].sheet_side(), Some(scanna::SheetSide::Back));
        assert_eq!(pages[0].bits_per_channel(), 16);
        assert_eq!(pages[1].bits_per_channel(), 8);
        let original = pages[0].render().unwrap();
        assert_eq!(
            original.as_rgb16().unwrap()[(0, 0)].0,
            [0x1042, 0x9107, 0xfebe]
        );
    }

    #[path = "documents.rs"]
    mod documents;

    fn run(
        after_front: impl FnOnce(&TcpListener, &AtomicBool) + Send + 'static,
    ) -> scanna::Acquisition {
        let cancel = Arc::<AtomicBool>::default();
        let flag = Arc::clone(&cancel);
        let (request, server) = serve(move |listener| after_front(listener, &flag));
        let result = scanner::acquire(request, cancel, ScanPreview::new(|_| {})).unwrap();
        server.join().unwrap();
        result
    }

    #[test]
    fn a_shared_handle_releases_a_stalled_job_and_delivers_the_front_once() {
        use std::sync::mpsc;
        let (ready, waiting) = mpsc::sync_channel(1);
        let (request, server) = serve(move |listener| {
            let mut stalled = accept(listener, NEXT);
            stalled
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8192\r\n\r\nabc")
                .unwrap();
            ready.send(()).unwrap();
            send(accept(listener, RELEASE), "204 No Content", &[]);
            drop(stalled);
        });
        let (send, reports) = mpsc::channel();
        let handle = scanna::ScanHandle::start(request, ScanPreview::new(|_| {}), move |report| {
            send.send(report).unwrap();
        })
        .unwrap();
        let observer = handle.clone();
        drop(handle);
        let deadline = Duration::from_secs(8);
        waiting.recv_timeout(deadline).unwrap();
        assert_eq!(observer.received(), 1);
        assert!(!observer.wait_timeout(Duration::ZERO).unwrap());
        observer.cancel();
        assert!(observer.wait_timeout(deadline).unwrap());
        let report = reports.try_recv().unwrap().unwrap();
        assert!(report.canceled && report.issue.is_none());
        assert_eq!(report.batch.pages.len(), 1);
        assert_eq!(report.batch.pages[0].dimensions(), [1320, 820]);
        assert_eq!(observer.received(), 1);
        assert!(matches!(
            reports.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
        server.join().unwrap();
    }

    #[test]
    fn waits_for_the_scanner_delay_then_receives_the_back_without_reposting() {
        let result = run(|listener, _| {
            let start = Instant::now();
            send(
                accept(listener, NEXT),
                "429 Too Many Requests\r\nRetry-After: 1",
                &[],
            );
            let ready = accept(listener, NEXT);
            assert!(start.elapsed() >= Duration::from_secs(1));
            send(ready, "200 OK", include_bytes!("../assets/sample.png"));
            send(accept(listener, RELEASE), "204 No Content", &[]);
        });
        assert!(!result.canceled && result.issue.is_none());
        assert_eq!(result.batch.pages.len(), 2);
    }

    #[test]
    fn excessive_delay_preserves_the_front_and_releases_the_feeder() {
        let result = run(|listener, _| {
            send(
                accept(listener, NEXT),
                "503 Unavailable\r\nRetry-After: 120",
                &[],
            );
            send(accept(listener, RELEASE), "204 No Content", &[]);
        });
        assert!(matches!(
            result.issue,
            Some(scanna::ScannerError::Network(NetworkError::ReadyTimeout))
        ));
        assert_eq!(result.batch.pages.len(), 1);
    }

    #[test]
    fn cancellation_during_retry_does_not_wait_for_the_whole_delay() {
        let result = run(|listener, cancel| {
            send(
                accept(listener, NEXT),
                "202 Accepted\r\nRetry-After: 55",
                &[],
            );
            std::thread::sleep(Duration::from_millis(100));
            cancel.store(true, Ordering::Relaxed);
            send(accept(listener, RELEASE), "204 No Content", &[]);
        });
        assert!(result.canceled && result.issue.is_none());
        assert_eq!(result.batch.pages.len(), 1);
    }

    #[test]
    fn cancellation_reaches_the_device_while_the_second_body_is_stalled() {
        let result = run(|listener, cancel| {
            let mut stalled = accept(listener, NEXT);
            stalled
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8192\r\n\r\nabc")
                .unwrap();
            cancel.store(true, Ordering::Relaxed);
            send(accept(listener, RELEASE), "204 No Content", &[]);
            drop(stalled);
        });
        assert!(result.canceled && result.issue.is_none());
        assert_eq!(result.batch.pages.len(), 1);
    }
}
