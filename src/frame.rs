use std::{future::Future, pin::Pin};

use crate::error::{ErrorKind, QrError};

pub type FrameFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub luma: Vec<u8>,
}

impl Frame {
    pub fn new(width: usize, height: usize, luma: Vec<u8>) -> Result<Self, QrError> {
        let invalid = || QrError::new(ErrorKind::InvalidArgument);
        let area = width.checked_mul(height).ok_or_else(invalid)?;
        if area == 0 || luma.len() != area {
            return Err(invalid());
        }
        Ok(Self {
            width,
            height,
            luma,
        })
    }
}

pub trait FrameSource: Send + Sync {
    fn next_frame(&self) -> FrameFuture<'_, Result<Frame, QrError>>;

    fn cancel(&self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_needs_one_luma_per_pixel() {
        let frame = Frame::new(2, 3, vec![7; 6]).expect("2*3 pixels");
        assert_eq!((frame.width, frame.height, frame.luma.len()), (2, 3, 6));

        let short = Frame::new(2, 3, vec![0; 5]).unwrap_err();
        assert_eq!(short.kind(), ErrorKind::InvalidArgument);
        let long = Frame::new(2, 3, vec![0; 7]).unwrap_err();
        assert_eq!(long.kind(), ErrorKind::InvalidArgument);
    }

    #[test]
    fn a_zero_area_frame_is_refused() {
        assert_eq!(
            Frame::new(0, 3, Vec::new()).unwrap_err().kind(),
            ErrorKind::InvalidArgument
        );
        assert_eq!(
            Frame::new(2, 0, Vec::new()).unwrap_err().kind(),
            ErrorKind::InvalidArgument
        );
    }

    #[test]
    fn dimensions_that_overflow_are_refused_not_panicked() {
        let error = Frame::new(usize::MAX, usize::MAX, Vec::new()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    }
}
