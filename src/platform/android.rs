use nsh::permissions::{self, Permission, PermissionError};

use crate::{
    backend::PermissionState,
    error::{ErrorKind, QrError},
    time,
};

const CAMERA: &str = "android.permission.CAMERA";

fn without_an_answer(error: PermissionError) -> Result<PermissionState, QrError> {
    match error {
        PermissionError::NotStarted | PermissionError::NoActivity(_) => {
            Ok(PermissionState::Undetermined)
        }
        _ => Err(QrError::new(ErrorKind::Backend)),
    }
}

pub(crate) async fn camera_permission() -> Result<PermissionState, QrError> {
    match permissions::state(CAMERA) {
        Ok(Permission::Granted) => Ok(PermissionState::Granted),
        Ok(Permission::Denied) => Ok(PermissionState::Denied),
        Ok(_) => Ok(PermissionState::Undetermined),
        Err(error) => without_an_answer(error),
    }
}

pub(crate) async fn request_camera_permission() -> Result<PermissionState, QrError> {
    match time::answer(permissions::request(&[CAMERA])).await? {
        Ok(states) => match states.first() {
            Some(Permission::Granted) => Ok(PermissionState::Granted),
            Some(Permission::Undeclared) => Err(QrError::new(ErrorKind::NotDeclared)),
            Some(_) => Ok(PermissionState::Denied),
            None => Err(QrError::new(ErrorKind::Backend)),
        },
        Err(error) => without_an_answer(error),
    }
}
