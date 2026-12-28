#![cfg(all(target_os = "linux", feature = "camera"))]

mod common;

use std::{
    path::PathBuf,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

use nsh_camera::{Camera, CameraId};
use nsh_qr_code::{
    GenerateOptions, QrScanner, ScanOptions, register_camera, unregister_frame_source,
};

const DEVICE: &str = "/dev/video0";
const TEXT: &str = "through a virtual camera";
const WIDTH: usize = 640;
const HEIGHT: usize = 480;

struct Feed {
    ffmpeg: Child,
    picture: PathBuf,
}

impl Feed {
    fn start() -> Self {
        let picture = std::env::temp_dir().join(format!("nsh-qr-code-{}.pgm", std::process::id()));
        std::fs::write(&picture, pgm_of(TEXT)).expect("the picture is written");
        let ffmpeg = Command::new("ffmpeg")
            .args(["-nostdin", "-loglevel", "error", "-re", "-loop", "1"])
            .args(["-framerate", "30", "-i"])
            .arg(&picture)
            .args(["-pix_fmt", "yuyv422", "-f", "v4l2", DEVICE])
            .spawn()
            .expect("ffmpeg starts");
        Self { ffmpeg, picture }
    }

    fn wait_until_it_is_a_camera(&mut self) {
        let camera = Camera::new();
        let deadline = Instant::now() + Duration::from_secs(20);
        while !shows_a_frame(&camera) {
            let stopped = self.ffmpeg.try_wait().expect("ffmpeg is watched");
            assert!(stopped.is_none(), "ffmpeg stopped: {stopped:?}");
            assert!(Instant::now() < deadline, "{DEVICE} never became a camera");
            thread::sleep(Duration::from_millis(200));
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        let _ = self.ffmpeg.kill();
        let _ = self.ffmpeg.wait();
        let _ = std::fs::remove_file(&self.picture);
    }
}

// why: GStreamer also lists a loopback node nobody feeds yet, so only a frame proves a camera.
fn shows_a_frame(camera: &Camera) -> bool {
    let Ok(device) = camera.open(&CameraId(DEVICE.to_owned())) else {
        return false;
    };
    let shown = device
        .start_preview()
        .is_ok_and(|preview| preview.next_frame().is_ok());
    let _ = device.close();
    shown
}

fn pgm_of(text: &str) -> Vec<u8> {
    let code = common::qr_frame(text.as_bytes(), &GenerateOptions::default(), 8);
    let mut pixels = vec![255u8; WIDTH * HEIGHT];
    let left = (WIDTH - code.width) / 2;
    let top = (HEIGHT - code.height) / 2;
    for (line, row) in code.luma.chunks(code.width).enumerate() {
        let from = (top + line) * WIDTH + left;
        pixels[from..from + code.width].copy_from_slice(row);
    }
    let mut file = format!("P5\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
    file.extend(pixels);
    file
}

#[test]
#[ignore = "needs a virtual camera"]
#[allow(clippy::field_reassign_with_default)]
fn the_scanner_reads_a_code_a_system_camera_shows() {
    let mut feed = Feed::start();
    feed.wait_until_it_is_a_camera();
    register_camera(Camera::new());
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let scanner = QrScanner::new();
            let mut options = ScanOptions::default();
            options.timeout = Some(Duration::from_secs(20));
            for _ in 0..2 {
                let found = scanner
                    .scan(&options)
                    .await
                    .expect("the camera shows a code");
                assert_eq!(found.text, TEXT);
            }
        });
    unregister_frame_source();
}
