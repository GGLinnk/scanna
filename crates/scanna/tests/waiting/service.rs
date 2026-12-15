//! Loopback feeder that leaves the next response under the test's control.

use scanna::{Scanner, scanner};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};

pub(super) const CAPS: &str = r#"<scan:ScannerCapabilities xmlns:scan="urn:scanner" xmlns:pwg="urn:pwg">
<scan:Adf><scan:AdfDuplexInputCaps>
<scan:MaxWidth>2550</scan:MaxWidth><scan:MaxHeight>3508</scan:MaxHeight>
<scan:DiscreteResolution><scan:XResolution>300</scan:XResolution><scan:YResolution>300</scan:YResolution></scan:DiscreteResolution>
<scan:ColorMode>RGB24</scan:ColorMode><pwg:DocumentFormat>image/png</pwg:DocumentFormat>
</scan:AdfDuplexInputCaps></scan:Adf></scan:ScannerCapabilities>"#;

pub(super) const NEXT: &str = "GET /eSCL/ScanJobs/8/NextDocument ";
pub(super) const RELEASE: &str = "DELETE /eSCL/ScanJobs/8 ";

pub(super) fn accept(listener: &TcpListener, expected: &str) -> TcpStream {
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

pub(super) fn send(mut stream: TcpStream, status: &str, data: &[u8]) {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        data.len()
    )
    .unwrap();
    stream.write_all(data).unwrap();
}

pub(super) fn serve(
    after_front: impl FnOnce(&TcpListener) + Send + 'static,
) -> (scanna::ScanRequest, std::thread::JoinHandle<()>) {
    serve_document(
        include_bytes!("../../assets/sample.png").to_vec(),
        after_front,
    )
}

pub(super) fn serve_document(
    first: Vec<u8>,
    after_first: impl FnOnce(&TcpListener) + Send + 'static,
) -> (scanna::ScanRequest, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let device = Scanner::airscan(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let server = std::thread::spawn(move || {
        let capabilities = if matches!(image::guess_format(&first), Ok(image::ImageFormat::Tiff)) {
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
