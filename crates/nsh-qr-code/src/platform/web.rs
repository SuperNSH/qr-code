use std::sync::Arc;

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use crate::{
    backend::{Backend, BackendFuture, PermissionState},
    error::{ErrorKind, QrError},
    frame::FrameSource,
};

pub(crate) struct NativeBackend;

fn camera_descriptor() -> Option<js_sys::Object> {
    let descriptor = js_sys::Object::new();
    js_sys::Reflect::set(
        &descriptor,
        &JsValue::from("name"),
        &JsValue::from("camera"),
    )
    .ok()?;
    Some(descriptor)
}

fn permission_error(error: JsValue) -> QrError {
    let denied = js_sys::Reflect::get(&error, &JsValue::from("name"))
        .ok()
        .and_then(|name| name.as_string())
        .is_some_and(|name| name == "NotAllowedError");
    if denied {
        QrError::new(ErrorKind::PermissionDenied)
    } else {
        QrError::new(ErrorKind::Backend)
    }
}

impl Backend for NativeBackend {
    fn camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async {
            let Some(window) = web_sys::window() else {
                return Ok(PermissionState::Undetermined);
            };
            let Ok(permissions) = window.navigator().permissions() else {
                return Ok(PermissionState::Undetermined);
            };
            let Some(descriptor) = camera_descriptor() else {
                return Ok(PermissionState::Undetermined);
            };
            let Ok(promise) = permissions.query(&descriptor) else {
                return Ok(PermissionState::Undetermined);
            };
            let Ok(status) = JsFuture::from(promise).await else {
                return Ok(PermissionState::Undetermined);
            };
            let Some(state) = status
                .dyn_into::<web_sys::PermissionStatus>()
                .ok()
                .map(|status| status.state())
            else {
                return Ok(PermissionState::Undetermined);
            };
            Ok(match state {
                web_sys::PermissionState::Granted => PermissionState::Granted,
                web_sys::PermissionState::Denied => PermissionState::Denied,
                _ => PermissionState::Undetermined,
            })
        })
    }

    fn request_camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async {
            let Some(window) = web_sys::window() else {
                return Err(QrError::new(ErrorKind::Backend));
            };
            let Ok(media_devices) = window.navigator().media_devices() else {
                return Err(QrError::new(ErrorKind::Backend));
            };
            let constraints = web_sys::MediaStreamConstraints::new();
            constraints.set_video_bool(true);
            let Ok(promise) = media_devices.get_user_media_with_constraints(&constraints) else {
                return Err(QrError::new(ErrorKind::Backend));
            };
            let stream = JsFuture::from(promise).await.map_err(permission_error)?;
            let Ok(stream) = stream.dyn_into::<web_sys::MediaStream>() else {
                return Err(QrError::new(ErrorKind::Backend));
            };
            for track in stream.get_tracks().iter() {
                if let Some(track) = track.dyn_ref::<web_sys::MediaStreamTrack>() {
                    track.stop();
                }
            }
            Ok(PermissionState::Granted)
        })
    }

    fn frame_source(&self) -> BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>> {
        Box::pin(async { Ok(None) })
    }
}
