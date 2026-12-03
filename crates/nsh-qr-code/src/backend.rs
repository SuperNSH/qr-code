use std::{future::Future, pin::Pin, sync::Arc};

use crate::{error::QrError, frame::FrameSource};

pub type BackendFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionState {
    Undetermined,
    Granted,
    Denied,
}

pub trait Backend: Send + Sync {
    fn camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>>;

    fn request_camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>>;

    fn frame_source(&self) -> BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>>;
}
