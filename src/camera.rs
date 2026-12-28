use std::sync::Arc;

use nsh_camera::{
    Camera, CameraDevice, CameraError, CameraPosition, ErrorKind as CameraErrorKind,
    Frame as Preview, PreviewStream,
};

use crate::{
    error::{ErrorKind, QrError},
    frame::{Frame, FrameFuture, FrameSource},
    registry::register_frame_source,
    time,
};

pub struct CameraFrames {
    preview: Arc<PreviewStream>,
    device: Option<CameraDevice>,
}

impl CameraFrames {
    pub fn new(preview: PreviewStream) -> Self {
        Self {
            preview: Arc::new(preview),
            device: None,
        }
    }

    pub fn open(camera: &Camera) -> Result<Self, QrError> {
        let found = camera.devices().map_err(opening)?;
        let wanted = found
            .iter()
            .find(|info| info.position == CameraPosition::Back)
            .or_else(|| found.first())
            .ok_or_else(|| QrError::new(ErrorKind::Unsupported))?;
        let device = camera.open(&wanted.id).map_err(opening)?;
        let preview = device.start_preview().map_err(opening)?;
        Ok(Self {
            preview: Arc::new(preview),
            device: Some(device),
        })
    }
}

impl FrameSource for CameraFrames {
    fn next_frame(&self) -> FrameFuture<'_, Result<Frame, QrError>> {
        let preview = Arc::clone(&self.preview);
        Box::pin(time::blocking(move || {
            luma(&preview.next_frame().map_err(streaming)?)
        }))
    }

    fn cancel(&self) {
        let _ = self.preview.close();
        if let Some(device) = &self.device {
            let _ = device.close();
        }
    }
}

pub fn register_camera(camera: Camera) {
    let camera = Arc::new(camera);
    register_frame_source(move || {
        let camera = Arc::clone(&camera);
        time::blocking(move || {
            CameraFrames::open(&camera).map(|frames| Arc::new(frames) as Arc<dyn FrameSource>)
        })
    });
}

fn luma(preview: &Preview) -> Result<Frame, QrError> {
    let width = preview.resolution.width as usize;
    let height = preview.resolution.height as usize;
    let (pixels, rest) = preview.data.as_chunks::<4>();
    if !rest.is_empty() || width.checked_mul(height) != Some(pixels.len()) {
        return Err(QrError::new(ErrorKind::Backend));
    }
    let grey = pixels
        .iter()
        .map(|&[red, green, blue, _]| {
            let sum = u32::from(red) * 77 + u32::from(green) * 150 + u32::from(blue) * 29;
            (sum >> 8) as u8
        })
        .collect();
    Frame::new(width, height, grey)
}

fn coded(error: &CameraError, unavailable: ErrorKind) -> QrError {
    let kind = match error.kind() {
        CameraErrorKind::PermissionDenied
        | CameraErrorKind::PermissionPermanentlyDenied
        | CameraErrorKind::PermissionRestricted => ErrorKind::PermissionDenied,
        CameraErrorKind::NotAvailable => unavailable,
        CameraErrorKind::AlreadyResolved | CameraErrorKind::Interrupted => {
            ErrorKind::FrameSourceClosed
        }
        _ => ErrorKind::Backend,
    };
    match error.status() {
        Some(status) => QrError::new(kind).with_status(status),
        None => QrError::new(kind),
    }
}

fn opening(error: CameraError) -> QrError {
    coded(&error, ErrorKind::Unsupported)
}

fn streaming(error: CameraError) -> QrError {
    coded(&error, ErrorKind::FrameSourceClosed)
}
