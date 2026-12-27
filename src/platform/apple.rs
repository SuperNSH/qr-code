use std::cell::Cell;

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaType, AVMediaTypeVideo};
use objc2_foundation::{NSBundle, NSString};

use crate::{
    backend::PermissionState,
    error::{ErrorKind, QrError},
    time,
};

const USAGE_KEY: &str = "NSCameraUsageDescription";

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

fn declares_usage() -> bool {
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(&NSString::from_str(USAGE_KEY))
        .is_some()
}

pub(crate) async fn camera_permission() -> Result<PermissionState, QrError> {
    let media = video_media_type()?;
    // SAFETY: reads the process's current video authorization; no prompt, no blocking.
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(media) };
    Ok(status_to_state(status))
}

pub(crate) async fn request_camera_permission() -> Result<PermissionState, QrError> {
    let current = camera_permission().await?;
    if current != PermissionState::Undetermined {
        return Ok(current);
    }
    // why: Apple kills a process that asks for the camera without a usage description.
    if !declares_usage() {
        return Err(QrError::new(ErrorKind::NotDeclared));
    }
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
    let granted = time::answer(answer)
        .await?
        .map_err(|_| QrError::new(ErrorKind::Backend))?;
    Ok(if granted {
        PermissionState::Granted
    } else {
        PermissionState::Denied
    })
}
