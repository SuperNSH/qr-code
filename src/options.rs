#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EccLevel {
    Low,
    Medium,
    Quartile,
    High,
}

impl EccLevel {
    pub(crate) fn to_qrcode(self) -> qrcode::EcLevel {
        match self {
            Self::Low => qrcode::EcLevel::L,
            Self::Medium => qrcode::EcLevel::M,
            Self::Quartile => qrcode::EcLevel::Q,
            Self::High => qrcode::EcLevel::H,
        }
    }
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanOptions {
    pub timeout: Option<std::time::Duration>,
}

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerateOptions {
    pub ec_level: Option<EccLevel>,
    pub quiet_zone: u32,
}

impl Default for GenerateOptions {
    fn default() -> Self {
        Self {
            ec_level: None,
            quiet_zone: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedQr {
    pub text: String,
    pub bytes: Vec<u8>,
    pub ec_level: EccLevel,
    pub version: u8,
    pub corners: [(usize, usize); 4],
    pub eci: Option<u32>,
    pub gs1: bool,
    pub application_indicator: Option<String>,
    pub structured_append: Option<StructuredAppend>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructuredAppend {
    pub index: u8,
    pub total: u8,
    pub parity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
    pub ec_level: EccLevel,
    pub version: u8,
    quiet_zone: u32,
}

impl QrMatrix {
    pub(crate) fn new(
        size: usize,
        modules: Vec<bool>,
        ec_level: EccLevel,
        version: u8,
        quiet_zone: u32,
    ) -> Self {
        Self {
            size,
            modules,
            ec_level,
            version,
            quiet_zone,
        }
    }

    pub fn to_svg(&self) -> String {
        let colors: Vec<qrcode::Color> = self
            .modules
            .iter()
            .map(|dark| {
                if *dark {
                    qrcode::Color::Dark
                } else {
                    qrcode::Color::Light
                }
            })
            .collect();
        qrcode::render::Renderer::<qrcode::render::svg::Color>::new(
            &colors,
            self.size,
            self.quiet_zone,
        )
        .module_dimensions(1, 1)
        .build()
    }
}
