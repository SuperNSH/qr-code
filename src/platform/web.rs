use tokio::sync::oneshot;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::{
    backend::PermissionState,
    error::{ErrorKind, QrError},
    time,
};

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

fn refusal(error: JsValue) -> Result<PermissionState, QrError> {
    let name = js_sys::Reflect::get(&error, &JsValue::from("name"))
        .ok()
        .and_then(|name| name.as_string());
    match name.as_deref() {
        Some("NotAllowedError") => Ok(PermissionState::Denied),
        Some("NotFoundError") => Err(QrError::new(ErrorKind::Unsupported)),
        _ => Err(QrError::new(ErrorKind::Backend)),
    }
}

fn stop_tracks(stream: JsValue) {
    let Ok(stream) = stream.dyn_into::<web_sys::MediaStream>() else {
        return;
    };
    for track in stream.get_tracks().iter() {
        if let Some(track) = track.dyn_ref::<web_sys::MediaStreamTrack>() {
            track.stop();
        }
    }
}

pub(crate) async fn camera_permission() -> Result<PermissionState, QrError> {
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
    let Ok(status) = time::answer(JsFuture::from(promise)).await? else {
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
}

pub(crate) async fn request_camera_permission() -> Result<PermissionState, QrError> {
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
    let (done, answer) = oneshot::channel();
    // why: a stream that arrives after the wait has ended must still have its tracks stopped.
    spawn_local(async move {
        let _ = done.send(JsFuture::from(promise).await.map(stop_tracks));
    });
    match time::answer(answer).await? {
        Ok(Ok(())) => Ok(PermissionState::Granted),
        Ok(Err(error)) => refusal(error),
        Err(_) => Err(QrError::new(ErrorKind::Backend)),
    }
}
