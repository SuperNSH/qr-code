use nsh_qr_code::{GenerateOptions, QrError, generate};

pub fn qr_svg(payload: &str) -> Result<String, QrError> {
    let matrix = generate(payload.as_bytes(), &GenerateOptions::default())?;
    Ok(matrix.to_svg())
}
