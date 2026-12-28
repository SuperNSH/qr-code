use std::{
    future::poll_fn,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    task::Poll,
    time::Duration,
};

use tokio::sync::oneshot;

use crate::{
    backend::{Backend, PermissionState},
    decode::decode_frame,
    error::{ErrorKind, QrError},
    frame::{Frame, FrameSource},
    options::{DecodedQr, ScanOptions},
    time,
};

type Answer = Result<DecodedQr, QrError>;

#[derive(Default)]
struct Gate {
    busy: bool,
    next_id: u64,
    waiting: Option<(u64, oneshot::Sender<Answer>)>,
    source: Option<Arc<dyn FrameSource>>,
}

struct Shared {
    backend: Arc<dyn Backend>,
    gate: Mutex<Gate>,
}

impl Shared {
    fn gate(&self) -> MutexGuard<'_, Gate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone)]
pub struct QrScanner {
    shared: Arc<Shared>,
}

impl QrScanner {
    pub fn new() -> Self {
        static PLATFORM: OnceLock<QrScanner> = OnceLock::new();
        PLATFORM
            .get_or_init(|| Self::from_arc(crate::platform::default_backend()))
            .clone()
    }

    pub fn with_backend(backend: impl Backend + 'static) -> Self {
        Self::from_arc(Arc::new(backend))
    }

    fn from_arc(backend: Arc<dyn Backend>) -> Self {
        Self {
            shared: Arc::new(Shared {
                backend,
                gate: Mutex::new(Gate::default()),
            }),
        }
    }

    pub async fn camera_permission(&self) -> Result<PermissionState, QrError> {
        self.shared.backend.camera_permission().await
    }

    pub async fn request_camera_permission(&self) -> Result<PermissionState, QrError> {
        self.shared.backend.request_camera_permission().await
    }

    pub async fn scan(&self, options: &ScanOptions) -> Result<DecodedQr, QrError> {
        if options.timeout == Some(Duration::ZERO) {
            return Err(QrError::new(ErrorKind::InvalidArgument));
        }
        let (sender, mut receiver) = oneshot::channel();
        let mut owner = {
            let mut gate = self.shared.gate();
            if gate.busy {
                return Err(QrError::new(ErrorKind::AlreadyRunning));
            }
            gate.busy = true;
            let generation = gate.next_id;
            gate.next_id += 1;
            gate.waiting = Some((generation, sender));
            Owner {
                shared: Arc::clone(&self.shared),
                generation,
                source: None,
            }
        };
        let answer = match options.timeout {
            Some(timeout) => tokio::select! {
                answer = self.scan_frames(&mut receiver, &mut owner) => answer,
                () = time::sleep(timeout) => Err(QrError::new(ErrorKind::Timeout)),
            },
            None => self.scan_frames(&mut receiver, &mut owner).await,
        };
        owner.finish();
        answer
    }

    async fn scan_frames(
        &self,
        receiver: &mut oneshot::Receiver<Answer>,
        owner: &mut Owner,
    ) -> Answer {
        let mut opening = self.shared.backend.frame_source();
        let source = tokio::select! {
            biased;
            stopped = &mut *receiver => {
                let late = poll_fn(|context| Poll::Ready(opening.as_mut().poll(context))).await;
                if let Poll::Ready(Ok(Some(source))) = late {
                    source.cancel();
                }
                return answer_of(stopped);
            }
            opened = &mut opening => match opened? {
                Some(source) => source,
                None => return Err(QrError::new(ErrorKind::Unsupported)),
            },
        };
        {
            let mut gate = self.shared.gate();
            if matches!(&gate.waiting, Some((id, _)) if *id == owner.generation) {
                gate.source = Some(Arc::clone(&source));
            } else {
                drop(gate);
                source.cancel();
                return Err(QrError::new(ErrorKind::Cancelled));
            }
        }
        owner.source = Some(Arc::clone(&source));
        tokio::select! {
            answer = scan_source(&source) => answer,
            stopped = receiver => answer_of(stopped),
        }
    }

    pub async fn stop(&self) -> Result<bool, QrError> {
        let (waiting, source) = {
            let mut gate = self.shared.gate();
            gate.busy = false;
            (gate.waiting.take(), gate.source.take())
        };
        if let Some(source) = source {
            source.cancel();
        }
        match waiting {
            Some((_, sender)) => {
                let _ = sender.send(Err(QrError::new(ErrorKind::Cancelled)));
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

fn answer_of(stopped: Result<Answer, oneshot::error::RecvError>) -> Answer {
    stopped.unwrap_or_else(|_| Err(QrError::new(ErrorKind::Backend)))
}

impl Default for QrScanner {
    fn default() -> Self {
        Self::new()
    }
}

async fn scan_source(source: &Arc<dyn FrameSource>) -> Answer {
    loop {
        let frame = source.next_frame().await?;
        match decode_elsewhere(frame).await {
            Ok(found) => {
                if let Some(first) = found.into_iter().next() {
                    return Ok(first);
                }
            }
            Err(error) if error.kind() == ErrorKind::DecodeFailed => {}
            Err(error) => return Err(error),
        }
        time::yield_now().await;
    }
}

pub(crate) async fn decode_elsewhere(frame: Frame) -> Result<Vec<DecodedQr>, QrError> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        return runtime
            .spawn_blocking(move || decode_frame(&frame))
            .await
            .unwrap_or_else(|_| Err(QrError::new(ErrorKind::Backend)));
    }
    decode_frame(&frame)
}

struct Owner {
    shared: Arc<Shared>,
    generation: u64,
    source: Option<Arc<dyn FrameSource>>,
}

impl Owner {
    fn finish(&mut self) {
        let owned = {
            let mut gate = self.shared.gate();
            let mine = matches!(&gate.waiting, Some((id, _)) if *id == self.generation);
            if mine {
                gate.waiting = None;
                gate.source = None;
                gate.busy = false;
            }
            mine
        };
        if let Some(source) = self.source.take()
            && owned
        {
            source.cancel();
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        future::{Future, pending},
        pin::pin,
        sync::{Arc, Mutex, MutexGuard, PoisonError},
        time::Duration,
    };

    use super::*;
    use crate::{
        fake::{FakeBackend, FakeFrameSource},
        frame::Frame,
        generate::generate,
        options::{GenerateOptions, ScanOptions},
    };

    fn run<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(future)
    }

    async fn settle(ready: impl Fn() -> bool) {
        for _ in 0..1000 {
            if ready() {
                return;
            }
            tokio::task::yield_now().await;
        }
        panic!("the scan never started");
    }

    #[derive(Clone, Default)]
    struct StalledSource {
        calls: Arc<Mutex<usize>>,
        cancels: Arc<Mutex<usize>>,
    }

    impl StalledSource {
        fn calls(&self) -> usize {
            *self.lock()
        }

        fn cancels(&self) -> usize {
            *self.cancels.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn lock(&self) -> MutexGuard<'_, usize> {
            self.calls.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    impl FrameSource for StalledSource {
        fn next_frame(&self) -> crate::frame::FrameFuture<'_, Result<Frame, QrError>> {
            *self.lock() += 1;
            Box::pin(pending())
        }

        fn cancel(&self) {
            *self.cancels.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        }
    }

    fn scanner_with(source: Arc<dyn FrameSource>) -> QrScanner {
        let backend = FakeBackend::new();
        backend.set_frame_source(Some(source));
        QrScanner::with_backend(backend)
    }

    fn code_and_blank_frames() -> Vec<Frame> {
        let matrix = generate(b"scan me", &GenerateOptions::default()).expect("encodes");
        let size = matrix.size + 8;
        let mut luma = vec![255u8; size * size];
        for y in 0..matrix.size {
            for x in 0..matrix.size {
                luma[(y + 4) * size + x + 4] = u8::from(!matrix.modules[y * matrix.size + x]) * 255;
            }
        }
        vec![
            Frame::new(8, 8, vec![128; 64]).expect("8*8 pixels"),
            Frame::new(size, size, luma).expect("one luma per pixel"),
        ]
    }

    #[test]
    fn a_scan_reads_the_code_from_a_later_frame() {
        let scanner = scanner_with(Arc::new(FakeFrameSource::new(code_and_blank_frames())));
        run(async {
            let decoded = scanner.scan(&ScanOptions::default()).await.expect("found");
            assert_eq!(decoded.text, "scan me");
        });
    }

    #[test]
    fn a_second_scan_is_refused_while_one_runs() {
        let stalled = Arc::new(StalledSource::default());
        let scanner = scanner_with(Arc::clone(&stalled) as Arc<dyn FrameSource>);
        run(async {
            let options = ScanOptions::default();
            let other = scanner.clone();
            let watched = Arc::clone(&stalled);
            let (answer, ()) = tokio::join!(scanner.scan(&options), async move {
                settle(|| watched.calls() == 1).await;
                let options = ScanOptions::default();
                let refused = other.scan(&options).await.unwrap_err();
                assert_eq!(refused.kind(), ErrorKind::AlreadyRunning);
                assert!(other.stop().await.expect("stop works"));
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Cancelled);

            let next = scanner.clone();
            let watched = Arc::clone(&stalled);
            let (answer, ()) = tokio::join!(scanner.scan(&options), async move {
                settle(|| watched.calls() == 2).await;
                assert!(next.stop().await.expect("stop works"));
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Cancelled);
        });
    }

    #[test]
    fn a_second_stop_reports_false() {
        let stalled = Arc::new(StalledSource::default());
        let scanner = scanner_with(Arc::clone(&stalled) as Arc<dyn FrameSource>);
        run(async {
            let options = ScanOptions::default();
            let other = scanner.clone();
            let watched = Arc::clone(&stalled);
            let (answer, ()) = tokio::join!(scanner.scan(&options), async move {
                settle(|| watched.calls() == 1).await;
                assert!(other.stop().await.expect("first stop"));
                assert!(!other.stop().await.expect("second stop"));
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Cancelled);
        });
    }

    #[test]
    fn stop_reports_false_with_no_scan_running() {
        let scanner = QrScanner::with_backend(FakeBackend::new());
        run(async {
            assert!(!scanner.stop().await.expect("stop works"));
        });
    }

    #[test]
    fn a_scan_without_a_registered_camera_is_unsupported() {
        let backend = FakeBackend::new();
        backend.set_frame_source(None);
        let scanner = QrScanner::with_backend(backend);
        run(async {
            let error = scanner.scan(&ScanOptions::default()).await.unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Unsupported);
            let again = scanner.scan(&ScanOptions::default()).await.unwrap_err();
            assert_eq!(again.kind(), ErrorKind::Unsupported);
        });
    }

    #[test]
    fn frames_ending_closes_the_scan() {
        let source = FakeFrameSource::new(vec![Frame::new(8, 8, vec![128; 64]).expect("8*8")]);
        let scanner = scanner_with(Arc::new(source));
        run(async {
            let error = scanner.scan(&ScanOptions::default()).await.unwrap_err();
            assert_eq!(error.kind(), ErrorKind::FrameSourceClosed);
        });
    }

    #[test]
    fn a_zero_timeout_is_refused_without_a_scan() {
        let stalled = Arc::new(StalledSource::default());
        let scanner = scanner_with(Arc::clone(&stalled) as Arc<dyn FrameSource>);
        run(async {
            let options = ScanOptions {
                timeout: Some(Duration::ZERO),
            };
            let error = scanner.scan(&options).await.unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidArgument);
            assert_eq!(stalled.calls(), 0, "no frames were asked for");
        });
    }

    #[test]
    fn a_scan_times_out_and_frees_the_gate() {
        let stalled = Arc::new(StalledSource::default());
        let scanner = scanner_with(Arc::clone(&stalled) as Arc<dyn FrameSource>);
        let options = ScanOptions {
            timeout: Some(Duration::from_secs(1)),
        };
        run(async {
            tokio::time::pause();
            let watched = Arc::clone(&stalled);
            let (answer, ()) = tokio::join!(scanner.scan(&options), async move {
                settle(|| watched.calls() == 1).await;
                tokio::time::advance(Duration::from_secs(2)).await;
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Timeout);
            assert_eq!(
                stalled.cancels(),
                1,
                "the timed-out scan cancelled its source"
            );

            let timed = options.clone();
            let watched = Arc::clone(&stalled);
            let (answer, ()) = tokio::join!(scanner.scan(&timed), async move {
                settle(|| watched.calls() == 2).await;
                tokio::time::advance(Duration::from_secs(2)).await;
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Timeout);
        });
    }

    #[derive(Clone, Default)]
    struct SlowBackend {
        calls: Arc<Mutex<usize>>,
        source: Arc<Mutex<Option<Arc<dyn FrameSource>>>>,
    }

    impl SlowBackend {
        fn calls(&self) -> usize {
            *self.calls.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn set_source(&self, source: Arc<dyn FrameSource>) {
            *self.source.lock().unwrap_or_else(PoisonError::into_inner) = Some(source);
        }
    }

    impl Backend for SlowBackend {
        fn camera_permission(
            &self,
        ) -> crate::backend::BackendFuture<'_, Result<PermissionState, QrError>> {
            Box::pin(std::future::ready(Ok(PermissionState::Undetermined)))
        }

        fn request_camera_permission(
            &self,
        ) -> crate::backend::BackendFuture<'_, Result<PermissionState, QrError>> {
            Box::pin(std::future::ready(Ok(PermissionState::Undetermined)))
        }

        fn frame_source(
            &self,
        ) -> crate::backend::BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>>
        {
            *self.calls.lock().unwrap_or_else(PoisonError::into_inner) += 1;
            let source = self
                .source
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            match source {
                Some(source) => Box::pin(std::future::ready(Ok(Some(source)))),
                None => Box::pin(pending()),
            }
        }
    }

    #[test]
    fn a_scan_dropped_while_awaiting_its_source_frees_the_gate() {
        let backend = SlowBackend::default();
        let scanner = QrScanner::with_backend(backend.clone());
        run(async {
            let options = ScanOptions::default();
            {
                let mut scan = pin!(scanner.scan(&options));
                let watched = backend.clone();
                tokio::select! {
                    answer = &mut scan => panic!("the sourceless scan answered: {answer:?}"),
                    () = settle(move || watched.calls() == 1) => {}
                }
            }
            backend.set_source(Arc::new(FakeFrameSource::new(code_and_blank_frames())));
            let decoded = scanner.scan(&options).await.expect("the gate was freed");
            assert_eq!(decoded.text, "scan me");
        });
    }

    #[test]
    fn a_slow_backend_call_is_bound_by_the_timeout() {
        let backend = SlowBackend::default();
        let scanner = QrScanner::with_backend(backend.clone());
        run(async {
            tokio::time::pause();
            let options = ScanOptions {
                timeout: Some(Duration::from_secs(1)),
            };
            let watched = backend.clone();
            let (answer, ()) = tokio::join!(scanner.scan(&options), async move {
                settle(|| watched.calls() == 1).await;
                tokio::time::advance(Duration::from_secs(2)).await;
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Timeout);
        });
    }

    #[derive(Clone, Default)]
    struct LateSourceBackend {
        calls: Arc<Mutex<usize>>,
        source: Arc<Mutex<Option<Arc<dyn FrameSource>>>>,
    }

    impl LateSourceBackend {
        fn calls(&self) -> usize {
            *self.calls.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn set_source(&self, source: Arc<dyn FrameSource>) {
            *self.source.lock().unwrap_or_else(PoisonError::into_inner) = Some(source);
        }
    }

    impl Backend for LateSourceBackend {
        fn camera_permission(
            &self,
        ) -> crate::backend::BackendFuture<'_, Result<PermissionState, QrError>> {
            Box::pin(std::future::ready(Ok(PermissionState::Undetermined)))
        }

        fn request_camera_permission(
            &self,
        ) -> crate::backend::BackendFuture<'_, Result<PermissionState, QrError>> {
            Box::pin(std::future::ready(Ok(PermissionState::Undetermined)))
        }

        fn frame_source(
            &self,
        ) -> crate::backend::BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>>
        {
            *self.calls.lock().unwrap_or_else(PoisonError::into_inner) += 1;
            let source = Arc::clone(&self.source);
            Box::pin(async move {
                loop {
                    let held = source
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    if let Some(source) = held {
                        return Ok(Some(source));
                    }
                    tokio::task::yield_now().await;
                }
            })
        }
    }

    #[test]
    fn a_source_arriving_after_a_stop_is_cancelled() {
        let backend = LateSourceBackend::default();
        let scanner = QrScanner::with_backend(backend.clone());
        let stalled = Arc::new(StalledSource::default());
        run(async {
            let options = ScanOptions::default();
            let other = scanner.clone();
            let watched = backend.clone();
            let feed = Arc::clone(&stalled);
            let (answer, ()) = tokio::join!(scanner.scan(&options), async move {
                settle(|| watched.calls() == 1).await;
                assert!(other.stop().await.expect("a scan was running"));
                watched.set_source(Arc::clone(&feed) as Arc<dyn FrameSource>);
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Cancelled);
            assert_eq!(
                stalled.cancels(),
                1,
                "the late source stops feeding on arrival"
            );
        });
    }

    #[test]
    fn dropping_the_call_cancels_the_frame_source() {
        let stalled = Arc::new(StalledSource::default());
        let scanner = scanner_with(Arc::clone(&stalled) as Arc<dyn FrameSource>);
        run(async {
            let options = ScanOptions::default();
            {
                let mut scan = pin!(scanner.scan(&options));
                let watched = Arc::clone(&stalled);
                tokio::select! {
                    answer = &mut scan => panic!("the stalled scan answered: {answer:?}"),
                    () = settle(move || watched.calls() == 1) => {}
                }
            }
            assert_eq!(stalled.cancels(), 1, "the owner going cancels the source");

            let next = scanner.clone();
            let watched = Arc::clone(&stalled);
            let (answer, ()) = tokio::join!(scanner.scan(&options), async move {
                settle(|| watched.calls() == 2).await;
                assert!(next.stop().await.expect("stop works"));
            });
            assert_eq!(answer.unwrap_err().kind(), ErrorKind::Cancelled);
        });
    }
}
