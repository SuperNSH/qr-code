use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    future::poll_fn,
    io,
    path::Path,
    pin::pin,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use zbus::{
    Connection, MatchRule, MessageStream, Variant, export::futures_core::Stream, message::Type,
};

use crate::{backend::PermissionState, error::QrError, time};

const DEVICES: &str = "/dev";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

static PORTAL_ANSWER: Mutex<Option<PermissionState>> = Mutex::new(None);
static REQUESTS: AtomicU64 = AtomicU64::new(0);

fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists() || std::env::var_os("SNAP").is_some()
}

fn is_camera(name: &str) -> bool {
    name.strip_prefix("video")
        .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

fn verdict(opened: impl IntoIterator<Item = io::Result<()>>) -> PermissionState {
    let mut refused = false;
    for attempt in opened {
        match attempt {
            Ok(()) => return PermissionState::Granted,
            Err(error) => refused |= error.kind() == io::ErrorKind::PermissionDenied,
        }
    }
    if refused {
        PermissionState::Denied
    } else {
        PermissionState::Granted
    }
}

fn device_access() -> PermissionState {
    let Ok(entries) = fs::read_dir(DEVICES) else {
        return PermissionState::Granted;
    };
    verdict(
        entries
            .flatten()
            .filter(|entry| entry.file_name().to_str().is_some_and(is_camera))
            .map(|entry| {
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(entry.path())
                    .map(drop)
            }),
    )
}

async fn ask_portal() -> zbus::Result<PermissionState> {
    let connection = Connection::session().await?;
    let sender = connection
        .unique_name()
        .map(|name| name.as_str().trim_start_matches(':').replace('.', "_"))
        .unwrap_or_default();
    let token = format!(
        "nsh_qr_{}_{}",
        std::process::id(),
        REQUESTS.fetch_add(1, Ordering::Relaxed)
    );
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface("org.freedesktop.portal.Request")
        .member("Response")
        .path(format!("{PORTAL_PATH}/request/{sender}/{token}"))
        .build()?;
    let mut responses = pin!(MessageStream::for_match_rule(rule, &connection, None).await?);
    let options = HashMap::from([("handle_token", Variant::from(token.as_str()))]);
    connection
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some("org.freedesktop.portal.Camera"),
            "AccessCamera",
            &(options,),
        )
        .await?;
    let response = poll_fn(|context| responses.as_mut().poll_next(context))
        .await
        .ok_or_else(|| zbus::Error::Failure("the portal closed".to_owned()))??;
    let (code, _): (u32, HashMap<String, zbus::OwnedVariant>) = response.body().deserialize()?;
    Ok(if code == 0 {
        PermissionState::Granted
    } else {
        PermissionState::Denied
    })
}

fn portal_answer() -> Option<PermissionState> {
    *PORTAL_ANSWER.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) async fn camera_permission() -> Result<PermissionState, QrError> {
    Ok(if sandboxed() {
        portal_answer().unwrap_or(PermissionState::Undetermined)
    } else {
        device_access()
    })
}

pub(crate) async fn request_camera_permission() -> Result<PermissionState, QrError> {
    if !sandboxed() {
        return Ok(device_access());
    }
    match time::answer(ask_portal()).await? {
        Ok(state) => {
            *PORTAL_ANSWER.lock().unwrap_or_else(PoisonError::into_inner) = Some(state);
            Ok(state)
        }
        // why: a sandbox without the camera portal still opens the devices it was granted.
        Err(_) => Ok(device_access()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused() -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }

    fn busy() -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::ResourceBusy))
    }

    #[test]
    fn only_video_nodes_are_cameras() {
        assert!(is_camera("video0") && is_camera("video12"));
        assert!(!is_camera("video") && !is_camera("video-codec") && !is_camera("null"));
    }

    #[test]
    fn the_camera_is_denied_only_when_every_node_refuses_it() {
        assert_eq!(verdict([refused(), refused()]), PermissionState::Denied);
        assert_eq!(verdict([refused(), busy()]), PermissionState::Denied);
        assert_eq!(verdict([refused(), Ok(())]), PermissionState::Granted);
        assert_eq!(verdict([busy()]), PermissionState::Granted);
        assert_eq!(verdict([]), PermissionState::Granted);
    }
}
