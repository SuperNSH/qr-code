mod common;

use std::{
    future::{Future, pending},
    pin::{Pin, pin},
    sync::{Arc, mpsc},
    time::Duration,
};

use nsh_qr_code::{
    Backend, ErrorKind, FakeBackend, FakeFrameSource, Frame, FrameSource, GenerateOptions,
    PermissionState, QrError, QrScanner, ScanOptions,
};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(future)
}

async fn within<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(Duration::from_secs(10), future)
        .await
        .expect("the call ends")
}

fn scanner_over(source: impl FrameSource + 'static) -> QrScanner {
    let fake = FakeBackend::new();
    fake.set_frame_source(Some(Arc::new(source)));
    QrScanner::with_backend(fake)
}

struct BlankForever;

impl FrameSource for BlankForever {
    fn next_frame(&self) -> Boxed<'_, Result<Frame, QrError>> {
        Box::pin(async { Frame::new(64, 64, vec![255; 64 * 64]) })
    }

    fn cancel(&self) {}
}

#[test]
fn stop_ends_a_scan_over_a_source_that_is_always_ready() {
    let (done, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let scanner = scanner_over(BlankForever);
        let outcome = run(async {
            let options = ScanOptions::default();
            let (outcome, ()) = tokio::join!(scanner.scan(&options), async {
                tokio::task::yield_now().await;
                scanner.stop().await.expect("stop works");
            });
            outcome
        });
        let _ = done.send(outcome.map_err(|error| error.kind()));
    });
    let outcome = answer
        .recv_timeout(Duration::from_secs(20))
        .expect("the scan lets stop() run");
    assert_eq!(outcome.unwrap_err(), ErrorKind::Cancelled);
}

struct NoSourceYet;

impl Backend for NoSourceYet {
    fn camera_permission(&self) -> Boxed<'_, Result<PermissionState, QrError>> {
        Box::pin(async { Ok(PermissionState::Undetermined) })
    }

    fn request_camera_permission(&self) -> Boxed<'_, Result<PermissionState, QrError>> {
        Box::pin(async { Ok(PermissionState::Undetermined) })
    }

    fn frame_source(&self) -> Boxed<'_, Result<Option<Arc<dyn FrameSource>>, QrError>> {
        Box::pin(pending())
    }
}

#[test]
fn stop_ends_a_scan_still_waiting_for_its_source() {
    let scanner = QrScanner::with_backend(NoSourceYet);
    run(within(async {
        let options = ScanOptions::default();
        let mut brief = ScanOptions::default();
        brief.timeout = Some(Duration::from_millis(10));
        let (first, second) = tokio::join!(scanner.scan(&options), async {
            tokio::task::yield_now().await;
            assert!(scanner.stop().await.expect("stop works"));
            scanner.scan(&brief).await
        });
        assert_eq!(first.unwrap_err().kind(), ErrorKind::Cancelled);
        assert_eq!(second.unwrap_err().kind(), ErrorKind::Timeout);
    }));
}

#[test]
fn a_frame_the_decoder_refuses_ends_the_scan() {
    let lying = Frame {
        width: 4,
        height: 4,
        luma: vec![0; 5],
    };
    let good = common::qr_frame(b"later", &GenerateOptions::default(), 4);
    let scanner = scanner_over(FakeFrameSource::new(vec![lying, good]));
    run(within(async {
        let error = scanner.scan(&ScanOptions::default()).await.unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    }));
}

#[test]
fn a_frame_is_decoded_away_from_the_calling_thread() {
    let frame = common::qr_frame(b"elsewhere", &GenerateOptions::default(), 4);
    let scanner = scanner_over(FakeFrameSource::new(vec![frame]));
    run(within(async {
        let options = ScanOptions::default();
        let mut scan = pin!(scanner.scan(&options));
        tokio::select! {
            biased;
            answer = &mut scan => panic!("the frame was decoded inside the first poll: {answer:?}"),
            () = std::future::ready(()) => {}
        }
        assert_eq!(scan.await.expect("found").text, "elsewhere");
    }));
}
