use std::{cell::Cell, sync::Arc};

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaType, AVMediaTypeVideo};

use crate::{
    backend::{Backend, BackendFuture, PermissionState},
    error::{ErrorKind, QrError},
    frame::FrameSource,
};

pub(crate) struct NativeBackend;

fn video_media_type() -> Result<&'static AVMediaType, QrError> {
    // SAFETY: a framework constant; reading it runs no code and touches no user data.
    unsafe { AVMediaTypeVideo }.ok_or_else(|| QrError::new(ErrorKind::Backend))
}

fn status_to_state(status: AVAuthorizationStatus) -> PermissionState {
    if status == AVAuthorizationStatus::Authorized {
        PermissionState::Granted
    } else if status == AVAuthorizationStatus::NotDetermined {
        PermissionState::Undetermined
    } else {
        PermissionState::Denied
    }
}

impl Backend for NativeBackend {
    fn camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async {
            let media = video_media_type()?;
            // SAFETY: reads the process's current video authorization; no prompt, no blocking.
            let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(media) };
            Ok(status_to_state(status))
        })
    }

    fn request_camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async {
            let media = video_media_type()?;
            let (done, answer) = tokio::sync::oneshot::channel::<bool>();
            let done = Cell::new(Some(done));
            let handler = RcBlock::new(move |granted: Bool| {
                if let Some(done) = done.take() {
                    let _ = done.send(granted.as_bool());
                }
            });
            // SAFETY: AVFoundation's documented class method; the block matches the completion handler signature.
            unsafe {
                AVCaptureDevice::requestAccessForMediaType_completionHandler(media, &handler);
            }
            let granted = answer.await.map_err(|_| QrError::new(ErrorKind::Backend))?;
            Ok(if granted {
                PermissionState::Granted
            } else {
                PermissionState::Denied
            })
        })
    }

    fn frame_source(&self) -> BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>> {
        Box::pin(async { Ok(None) })
    }
}
