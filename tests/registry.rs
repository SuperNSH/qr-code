mod common;

use std::sync::Arc;

use nsh_qr_code::{
    ErrorKind, FakeFrameSource, FrameSource, GenerateOptions, QrError, QrScanner, ScanOptions,
    register_frame_source, unregister_frame_source,
};

#[test]
fn a_registered_source_feeds_the_platform_scanner() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let scanner = QrScanner::new();
            let options = ScanOptions::default();
            let none = scanner.scan(&options).await.unwrap_err();
            assert_eq!(none.kind(), ErrorKind::Unsupported);

            register_frame_source(|| async {
                let frame = common::qr_frame(b"registered", &GenerateOptions::default(), 4);
                Ok(Arc::new(FakeFrameSource::new(vec![frame])) as Arc<dyn FrameSource>)
            });
            let found = scanner
                .scan(&options)
                .await
                .expect("the source feeds a code");
            assert_eq!(found.text, "registered");

            register_frame_source(|| async { Err(QrError::new(ErrorKind::PermissionDenied)) });
            let refused = scanner.scan(&options).await.unwrap_err();
            assert_eq!(refused.kind(), ErrorKind::PermissionDenied);

            unregister_frame_source();
            let gone = scanner.scan(&options).await.unwrap_err();
            assert_eq!(gone.kind(), ErrorKind::Unsupported);
        });
}
