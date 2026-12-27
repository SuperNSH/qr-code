use crate::{backend::PermissionState, error::QrError};

pub(crate) async fn camera_permission() -> Result<PermissionState, QrError> {
    Ok(PermissionState::Undetermined)
}

pub(crate) async fn request_camera_permission() -> Result<PermissionState, QrError> {
    Ok(PermissionState::Undetermined)
}
