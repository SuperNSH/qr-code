use std::time::Duration;

use nsh_core::prelude::*;

use crate::{
    DecodedQr, EccLevel, ErrorKind, Frame, GenerateOptions, PermissionState, QrError, QrScanner,
    ScanOptions, generate, scanner::decode_elsewhere,
};

#[derive(JsObject, Clone, Debug, Default)]
pub struct NativeGenerateOptions {
    pub ec_level: Option<String>,
    pub quiet_zone: Option<u32>,
}

#[derive(JsObject, Clone, Debug, Default)]
pub struct NativeScanOptions {
    pub timeout_ms: Option<u64>,
}

#[derive(JsObject, Clone, Debug, PartialEq)]
pub struct NativeDecodedQr {
    pub text: String,
    pub bytes: Vec<u8>,
    pub ec_level: String,
    pub version: u32,
    pub corners: Vec<u32>,
    pub eci: Option<u32>,
    pub gs1: bool,
    pub application_indicator: Option<String>,
    pub structured_append: Option<Vec<u32>>,
}

#[class]
pub struct NativeQrCode {
    scanner: QrScanner,
}

#[class]
impl NativeQrCode {
    pub fn new() -> NativeQrCode {
        NativeQrCode {
            scanner: QrScanner::new(),
        }
    }

    pub async fn decode_image(
        this: Instance<Self>,
        width: u32,
        height: u32,
        luma: Vec<u8>,
    ) -> Result<Vec<NativeDecodedQr>, JsError> {
        let _ = this;
        let frame = Frame::new(width as usize, height as usize, luma).map_err(into_js)?;
        let found = decode_elsewhere(frame).await.map_err(into_js)?;
        Ok(found.into_iter().map(native_qr).collect())
    }

    pub async fn generate(
        this: Instance<Self>,
        data: Vec<u8>,
        options: Option<NativeGenerateOptions>,
    ) -> Result<String, JsError> {
        let _ = this;
        let options = to_generate_options(options.unwrap_or_default())?;
        let matrix = generate(&data, &options).map_err(into_js)?;
        Ok(matrix.to_svg())
    }

    pub async fn camera_permission(this: Instance<Self>) -> Result<String, JsError> {
        let scanner = this.with(|native| native.scanner.clone());
        let state = scanner.camera_permission().await.map_err(into_js)?;
        Ok(permission_name(state).to_owned())
    }

    pub async fn request_camera_permission(this: Instance<Self>) -> Result<String, JsError> {
        let scanner = this.with(|native| native.scanner.clone());
        let state = scanner.request_camera_permission().await.map_err(into_js)?;
        Ok(permission_name(state).to_owned())
    }

    pub async fn scan(
        this: Instance<Self>,
        options: Option<NativeScanOptions>,
    ) -> Result<NativeDecodedQr, JsError> {
        let scanner = this.with(|native| native.scanner.clone());
        let options = to_scan_options(options.unwrap_or_default());
        let decoded = scanner.scan(&options).await.map_err(into_js)?;
        Ok(native_qr(decoded))
    }

    pub async fn stop(this: Instance<Self>) -> Result<bool, JsError> {
        let scanner = this.with(|native| native.scanner.clone());
        scanner.stop().await.map_err(into_js)
    }
}

impl Default for NativeQrCode {
    fn default() -> Self {
        Self::new()
    }
}

fn into_js(error: QrError) -> JsError {
    JsError::Error(error.kind().message().to_owned()).with_code(error.code())
}

fn invalid(message: &str) -> JsError {
    JsError::Error(message.to_owned()).with_code(ErrorKind::InvalidArgument.code())
}

fn permission_name(state: PermissionState) -> &'static str {
    match state {
        PermissionState::Undetermined => "undetermined",
        PermissionState::Granted => "granted",
        PermissionState::Denied => "denied",
    }
}

fn ec_level_name(level: EccLevel) -> &'static str {
    match level {
        EccLevel::Low => "low",
        EccLevel::Medium => "medium",
        EccLevel::Quartile => "quartile",
        EccLevel::High => "high",
    }
}

fn ec_level_of(name: &str) -> Option<EccLevel> {
    match name {
        "low" => Some(EccLevel::Low),
        "medium" => Some(EccLevel::Medium),
        "quartile" => Some(EccLevel::Quartile),
        "high" => Some(EccLevel::High),
        _ => None,
    }
}

fn native_qr(decoded: DecodedQr) -> NativeDecodedQr {
    NativeDecodedQr {
        text: decoded.text,
        bytes: decoded.bytes,
        ec_level: ec_level_name(decoded.ec_level).to_owned(),
        version: u32::from(decoded.version),
        corners: decoded
            .corners
            .iter()
            .flat_map(|&(x, y)| [x as u32, y as u32])
            .collect(),
        eci: decoded.eci,
        gs1: decoded.gs1,
        application_indicator: decoded.application_indicator,
        structured_append: decoded.structured_append.map(|part| {
            [part.index, part.total, part.parity]
                .map(u32::from)
                .to_vec()
        }),
    }
}

fn to_generate_options(options: NativeGenerateOptions) -> Result<GenerateOptions, JsError> {
    let ec_level = match options.ec_level.as_deref() {
        None => None,
        Some(name) => Some(ec_level_of(name).ok_or_else(|| {
            invalid("ecLevel must be \"low\", \"medium\", \"quartile\" or \"high\"")
        })?),
    };
    Ok(GenerateOptions {
        ec_level,
        quiet_zone: options.quiet_zone.unwrap_or(4),
    })
}

fn to_scan_options(options: NativeScanOptions) -> ScanOptions {
    ScanOptions {
        timeout: options.timeout_ms.map(Duration::from_millis),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StructuredAppend;

    #[test]
    fn each_permission_has_the_name_tsx_uses() {
        assert_eq!(
            permission_name(PermissionState::Undetermined),
            "undetermined"
        );
        assert_eq!(permission_name(PermissionState::Granted), "granted");
        assert_eq!(permission_name(PermissionState::Denied), "denied");
    }

    #[test]
    fn each_level_has_the_name_tsx_uses_and_back() {
        for name in ["low", "medium", "quartile", "high"] {
            assert_eq!(ec_level_name(ec_level_of(name).expect("known")), name);
        }
        assert!(ec_level_of("ultra").is_none());
    }

    #[test]
    fn an_unknown_level_is_refused_and_a_known_one_is_kept() {
        let refused = NativeGenerateOptions {
            ec_level: Some("ultra".to_owned()),
            ..NativeGenerateOptions::default()
        };
        assert!(to_generate_options(refused).is_err());

        let high = NativeGenerateOptions {
            ec_level: Some("high".to_owned()),
            quiet_zone: Some(2),
        };
        let options = to_generate_options(high).expect("known level");
        assert_eq!(
            options,
            GenerateOptions {
                ec_level: Some(EccLevel::High),
                quiet_zone: 2,
            }
        );
    }

    #[test]
    fn unset_options_keep_the_defaults() {
        assert_eq!(
            to_generate_options(NativeGenerateOptions::default()).ok(),
            Some(GenerateOptions::default())
        );
        assert_eq!(
            to_scan_options(NativeScanOptions::default()),
            ScanOptions::default()
        );
    }

    #[test]
    fn the_corners_flatten_to_xy_pairs() {
        let native = native_qr(DecodedQr {
            text: "corner".to_owned(),
            bytes: b"corner".to_vec(),
            ec_level: EccLevel::High,
            version: 1,
            corners: [(1, 2), (3, 4), (5, 6), (7, 8)],
            eci: Some(26),
            gs1: true,
            application_indicator: None,
            structured_append: Some(StructuredAppend {
                index: 1,
                total: 3,
                parity: 9,
            }),
        });
        assert_eq!(native.corners, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(native.structured_append, Some(vec![1, 3, 9]));
        assert_eq!((native.eci, native.gs1), (Some(26), true));
        assert_eq!(native.ec_level, "high");
        assert_eq!(native.version, 1);
    }
}
