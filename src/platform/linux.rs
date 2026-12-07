use std::sync::Arc;

use crate::{
    backend::{Backend, BackendFuture, PermissionState},
    error::QrError,
    frame::FrameSource,
};

pub(crate) struct NativeBackend;

impl Backend for NativeBackend {
    fn camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async { Ok(PermissionState::Granted) })
    }

    fn request_camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async { Ok(PermissionState::Granted) })
    }

    fn frame_source(&self) -> BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>> {
        Box::pin(async { Ok(None) })
    }
}
