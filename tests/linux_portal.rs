#![cfg(target_os = "linux")]

use std::{collections::HashMap, time::Duration};

use nsh_qr_code::{PermissionState, QrScanner};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, message::Header};

struct Camera {
    response: u32,
}

#[zbus::interface(name = "org.freedesktop.portal.Camera")]
impl Camera {
    async fn access_camera(
        &self,
        options: HashMap<String, OwnedVariant>,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let caller = header
            .sender()
            .ok_or_else(|| zbus::fdo::Error::Failed("no sender".to_owned()))?;
        let token = options
            .get("handle_token")
            .and_then(|value| value.downcast_ref::<&str>().ok())
            .ok_or_else(|| zbus::fdo::Error::Failed("no handle_token".to_owned()))?;
        let sender = caller.trim_start_matches(':').replace('.', "_");
        let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
        let results: HashMap<&str, Variant<'_>> = HashMap::new();
        connection
            .emit_signal(
                Some(caller),
                path.as_str(),
                "org.freedesktop.portal.Request",
                "Response",
                &(self.response, results),
            )
            .await?;
        OwnedObjectPath::try_from(path).map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }
}

#[test]
#[ignore = "needs a private session bus and a sandbox marker"]
fn a_sandboxed_app_asks_the_camera_portal() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    for (response, wanted) in [(1, PermissionState::Denied), (0, PermissionState::Granted)] {
        runtime.block_on(async {
            let portal = zbus::connection::Builder::session()
                .name("org.freedesktop.portal.Desktop")
                .serve_at("/org/freedesktop/portal/desktop", Camera { response })
                .build()
                .await
                .expect("a private session bus");
            let state = tokio::time::timeout(
                Duration::from_secs(20),
                QrScanner::new().request_camera_permission(),
            )
            .await
            .expect("the request ends")
            .expect("the portal answers");
            assert_eq!(state, wanted);
            portal.close().await.expect("the portal closes");
        });
    }
}
