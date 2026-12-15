//! Exercise process-wide settings in a separate test binary.

#[path = "waiting/service.rs"]
mod service;

use scanna::{AirScanTimeouts, ScanPreview, ScannerError, scanner};
use service::{NEXT, RELEASE, accept, send, serve};
use std::io::Write;
use std::time::{Duration, Instant};

#[test]
fn separate_header_and_page_limits_survive_configuration_changes_and_allow_recovery() {
    assert_eq!(AirScanTimeouts::current(), AirScanTimeouts::DEFAULT);
    for (headers, page, partial_body) in [(1_u32, 6_u32, false), (6, 1, true)] {
        let limits = AirScanTimeouts {
            header_seconds: headers.try_into().unwrap(),
            page_seconds: page.try_into().unwrap(),
        };
        limits.apply();
        assert_eq!(AirScanTimeouts::current(), limits);
        let (request, server) = serve(move |listener| {
            // The current acquisition must retain both limits for the second side.
            AirScanTimeouts::DEFAULT.apply();
            let mut stalled = accept(listener, NEXT);
            let start = Instant::now();
            if partial_body {
                stalled
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8192\r\n\r\nabc")
                    .unwrap();
            }
            send(accept(listener, RELEASE), "204 No Content", &[]);
            assert!(
                (Duration::from_millis(650)..Duration::from_secs(4)).contains(&start.elapsed())
            );
            drop(stalled);
        });
        let result =
            scanner::acquire(request, Default::default(), ScanPreview::new(|_| {})).unwrap();
        server.join().unwrap();
        assert!(!result.canceled);
        assert!(
            matches!(result.issue, Some(ScannerError::Network(ref error)) if error.is_timeout()),
            "{:?}",
            result.issue
        );
        assert_eq!(result.batch.pages.len(), 1);
        assert_eq!(
            result.batch.pages[0].sheet_side(),
            Some(scanna::SheetSide::Front)
        );
        assert_eq!(AirScanTimeouts::current(), AirScanTimeouts::DEFAULT);
    }
    let (request, server) = serve(|listener| {
        send(
            accept(listener, NEXT),
            "200 OK",
            include_bytes!("../assets/sample.png"),
        );
        send(accept(listener, RELEASE), "204 No Content", &[]);
    });
    let result = scanner::acquire(request, Default::default(), ScanPreview::new(|_| {})).unwrap();
    server.join().unwrap();
    assert!(result.issue.is_none() && !result.canceled);
    assert_eq!(result.batch.pages.len(), 2);
}
