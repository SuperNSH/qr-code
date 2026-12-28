mod backend;
#[cfg(feature = "camera")]
mod camera;
mod decode;
mod error;
mod fake;
mod frame;
mod generate;
mod native;
mod options;
mod payload;
mod platform;
mod registry;
mod scanner;
mod time;

use nsh_core::prelude::*;

pub use backend::{Backend, BackendFuture, PermissionState};
#[cfg(feature = "camera")]
pub use camera::{CameraFrames, register_camera};
pub use decode::decode_frame;
pub use error::{ErrorKind, QrError};
pub use fake::{FakeBackend, FakeFrameSource};
pub use frame::{Frame, FrameFuture, FrameSource};
pub use generate::generate;
pub use native::NativeQrCode;
pub use options::{DecodedQr, EccLevel, GenerateOptions, QrMatrix, ScanOptions, StructuredAppend};
pub use registry::{register_frame_source, unregister_frame_source};
pub use scanner::QrScanner;

#[native_module("nsh-qr-code/native")]
fn native(registry: &mut Registry) {
    registry.class::<NativeQrCode>();
}
