use nsh_qr_code::{PermissionState, QrError, QrScanner};

fn name(state: Result<PermissionState, QrError>) -> String {
    match state {
        Ok(PermissionState::Undetermined) => "undetermined".to_owned(),
        Ok(PermissionState::Granted) => "granted".to_owned(),
        Ok(PermissionState::Denied) => "denied".to_owned(),
        Err(error) => error.code().to_owned(),
    }
}

fn expected(variable: &str) -> String {
    std::env::var(variable).unwrap_or_else(|_| panic!("set {variable}"))
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(future)
}

#[test]
#[ignore = "needs a system CI has set up"]
fn the_camera_permission_is_what_the_system_says() {
    let state = name(run(QrScanner::new().camera_permission()));
    let wanted = expected("QR_EXPECT_CHECK");
    assert!(
        wanted.split('|').any(|one| one == state),
        "check answered {state}, expected {wanted}"
    );
}

#[test]
#[ignore = "needs a system CI has set up"]
fn a_camera_request_is_answered_from_the_system() {
    let state = name(run(QrScanner::new().request_camera_permission()));
    let wanted = expected("QR_EXPECT_REQUEST");
    assert!(
        wanted.split('|').any(|one| one == state),
        "request answered {state}, expected {wanted}"
    );
}
