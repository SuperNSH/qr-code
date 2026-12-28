use windows::{
    Security::Authorization::AppCapabilityAccess::{AppCapability, AppCapabilityAccessStatus},
    Win32::{
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
        Storage::Packaging::Appx::GetCurrentPackageFullName,
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
            RegGetValueW,
        },
    },
    core::{PCWSTR, h, w},
};

use crate::{
    backend::PermissionState,
    error::{ErrorKind, QrError},
    time,
};

const CONSENT: PCWSTR =
    w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam");
const DESKTOP_CONSENT: PCWSTR = w!(
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam\NonPackaged"
);
const POLICY: PCWSTR = w!(r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy");
const FORCE_DENY: u32 = 2;

fn text(root: HKEY, key: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 16];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: the buffer is writable for the number of bytes passed with it.
    let status = unsafe {
        RegGetValueW(
            root,
            key,
            w!("Value"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let length = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

fn camera_policy() -> Option<u32> {
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: the value is a u32, writable for the four bytes passed with it.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            POLICY,
            w!("LetAppsAccessCamera"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut bytes),
        )
    };
    (status == ERROR_SUCCESS).then_some(value)
}

fn verdict(switches: &[Option<String>], policy: Option<u32>) -> PermissionState {
    let off = switches
        .iter()
        .flatten()
        .any(|switch| switch.eq_ignore_ascii_case("Deny"));
    if off || policy == Some(FORCE_DENY) {
        PermissionState::Denied
    } else {
        PermissionState::Granted
    }
}

fn privacy_settings() -> PermissionState {
    let switches = [
        text(HKEY_LOCAL_MACHINE, CONSENT),
        text(HKEY_CURRENT_USER, CONSENT),
        text(HKEY_CURRENT_USER, DESKTOP_CONSENT),
    ];
    verdict(&switches, camera_policy())
}

fn packaged() -> bool {
    let mut length = 0u32;
    // SAFETY: the length is writable, and no buffer asks only for the size.
    let answer = unsafe { GetCurrentPackageFullName(&raw mut length, None) };
    answer == ERROR_INSUFFICIENT_BUFFER || answer == ERROR_SUCCESS
}

fn failed(error: windows::core::Error) -> QrError {
    QrError::new(ErrorKind::Backend).with_status(i64::from(error.code().0))
}

async fn access(prompt: bool) -> Result<PermissionState, QrError> {
    // why: AppCapability can crash a process that has no package identity.
    if !packaged() {
        return Ok(privacy_settings());
    }
    let capability = AppCapability::Create(h!("webcam")).map_err(failed)?;
    let mut status = capability.CheckAccess().map_err(failed)?;
    if prompt && status == AppCapabilityAccessStatus::UserPromptRequired {
        let asked = capability.RequestAccessAsync().map_err(failed)?;
        status = time::answer(asked.into_future()).await?.map_err(failed)?;
    }
    Ok(match status {
        AppCapabilityAccessStatus::Allowed => PermissionState::Granted,
        AppCapabilityAccessStatus::UserPromptRequired => PermissionState::Undetermined,
        AppCapabilityAccessStatus::NotDeclaredByApp => privacy_settings(),
        _ => PermissionState::Denied,
    })
}

pub(crate) async fn camera_permission() -> Result<PermissionState, QrError> {
    access(false).await
}

pub(crate) async fn request_camera_permission() -> Result<PermissionState, QrError> {
    access(true).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn switch(value: &str) -> Option<String> {
        Some(value.to_owned())
    }

    #[test]
    fn any_switch_that_is_off_denies_the_camera() {
        assert_eq!(verdict(&[None, None], None), PermissionState::Granted);
        assert_eq!(
            verdict(&[switch("Allow"), switch("Allow")], Some(0)),
            PermissionState::Granted
        );
        assert_eq!(
            verdict(&[switch("Allow"), None, switch("deny")], None),
            PermissionState::Denied
        );
        assert_eq!(
            verdict(&[switch("Allow")], Some(FORCE_DENY)),
            PermissionState::Denied
        );
    }
}
