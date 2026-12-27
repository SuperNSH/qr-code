use std::{
    future::Future,
    sync::{Arc, Mutex, PoisonError},
};

use crate::{backend::BackendFuture, error::QrError, frame::FrameSource};

type Opened = Result<Arc<dyn FrameSource>, QrError>;
type Open = Arc<dyn Fn() -> BackendFuture<'static, Opened> + Send + Sync>;

static REGISTERED: Mutex<Option<Open>> = Mutex::new(None);

fn registered() -> std::sync::MutexGuard<'static, Option<Open>> {
    REGISTERED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn register_frame_source<F, R>(open: F)
where
    F: Fn() -> R + Send + Sync + 'static,
    R: Future<Output = Result<Arc<dyn FrameSource>, QrError>> + 'static,
{
    *registered() = Some(Arc::new(move || Box::pin(open())));
}

pub fn unregister_frame_source() {
    *registered() = None;
}

pub(crate) async fn open_registered() -> Result<Option<Arc<dyn FrameSource>>, QrError> {
    let Some(open) = registered().clone() else {
        return Ok(None);
    };
    open().await.map(Some)
}
