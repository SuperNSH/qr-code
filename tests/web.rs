#![cfg(target_arch = "wasm32")]

use std::{future::Future, pin::Pin, sync::Arc};

use nsh_qr_code::{
    ErrorKind, FakeBackend, Frame, FrameSource, PermissionState, QrError, QrScanner, ScanOptions,
};
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

async fn sleep(milliseconds: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .expect("a window")
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, milliseconds)
            .expect("a timer");
    });
    JsFuture::from(promise).await.expect("the timer fires");
}

struct Stalled;

impl FrameSource for Stalled {
    fn next_frame(&self) -> Boxed<'_, Result<Frame, QrError>> {
        Box::pin(std::future::pending())
    }

    fn cancel(&self) {}
}

struct BlankForever;

impl FrameSource for BlankForever {
    fn next_frame(&self) -> Boxed<'_, Result<Frame, QrError>> {
        Box::pin(async { Frame::new(64, 64, vec![255; 64 * 64]) })
    }

    fn cancel(&self) {}
}

fn scanner_over(source: impl FrameSource + 'static) -> QrScanner {
    let fake = FakeBackend::new();
    fake.set_frame_source(Some(Arc::new(source)));
    QrScanner::with_backend(fake)
}

#[wasm_bindgen_test]
async fn a_scan_times_out_in_the_browser() {
    let mut options = ScanOptions::default();
    options.timeout = Some(std::time::Duration::from_millis(200));
    let error = scanner_over(Stalled).scan(&options).await.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Timeout);
}

#[wasm_bindgen_test]
async fn stop_ends_a_scan_over_a_source_that_is_always_ready() {
    let scanner = scanner_over(BlankForever);
    let stopper = scanner.clone();
    wasm_bindgen_futures::spawn_local(async move {
        sleep(100).await;
        stopper.stop().await.expect("stop works");
    });
    let error = scanner.scan(&ScanOptions::default()).await.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Cancelled);
}

#[wasm_bindgen_test]
async fn the_browser_answers_a_camera_request() {
    let wanted = match option_env!("QR_WEB_CAMERA") {
        Some("denied") => PermissionState::Denied,
        Some("granted") => PermissionState::Granted,
        _ => return,
    };
    let scanner = QrScanner::new();
    let answer = scanner.request_camera_permission().await;
    assert_eq!(answer.expect("an answer, not an error"), wanted);
}
