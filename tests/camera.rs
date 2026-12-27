#![cfg(feature = "camera")]

mod common;

use std::sync::Arc;

use nsh_camera::{
    Camera, CameraId, CameraInfo, CameraPosition, FakeBackend, Frame as Preview, Orientation,
    Resolution,
};
use nsh_qr_code::{
    CameraFrames, ErrorKind, GenerateOptions, QrScanner, ScanOptions, register_camera,
    unregister_frame_source,
};

fn preview_of(text: &str) -> Preview {
    let frame = common::qr_frame(text.as_bytes(), &GenerateOptions::default(), 4);
    Preview {
        data: frame
            .luma
            .iter()
            .flat_map(|&grey| [grey, grey, grey, 255])
            .collect(),
        resolution: Resolution {
            width: frame.width as u32,
            height: frame.height as u32,
        },
        orientation: Orientation::PortraitUp,
    }
}

fn camera_showing(previews: Vec<Preview>) -> Camera {
    let fake = FakeBackend::new();
    fake.with_devices(vec![CameraInfo {
        id: CameraId("back".to_owned()),
        name: "Back".to_owned(),
        position: CameraPosition::Back,
    }]);
    fake.queue_frames(previews);
    Camera::with_backend(Arc::new(fake))
}

#[test]
fn the_platform_scanner_reads_a_code_the_camera_shows() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let scanner = QrScanner::new();
            let options = ScanOptions::default();

            register_camera(camera_showing(vec![preview_of("through the camera")]));
            let found = scanner
                .scan(&options)
                .await
                .expect("the preview has a code");
            assert_eq!(found.text, "through the camera");
            let over = scanner.scan(&options).await.unwrap_err();
            assert_eq!(over.kind(), ErrorKind::FrameSourceClosed);

            register_camera(Camera::with_backend(Arc::new(FakeBackend::new())));
            let missing = scanner.scan(&options).await.unwrap_err();
            assert_eq!(missing.kind(), ErrorKind::Unsupported);
            unregister_frame_source();
        });
}

#[test]
fn a_cancelled_camera_feeds_no_more_frames() {
    use nsh_qr_code::FrameSource;

    let frames = CameraFrames::open(&camera_showing(vec![preview_of("unused")])).expect("opens");
    frames.cancel();
    let error = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(frames.next_frame())
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::FrameSourceClosed);
}
