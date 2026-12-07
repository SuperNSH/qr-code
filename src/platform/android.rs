use std::{
    panic::catch_unwind,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use jni::{
    Env, JavaVM, jni_sig, jni_str,
    objects::{JObject, JValue},
    sys::{jint, jobject},
};

use crate::{
    backend::{Backend, BackendFuture, PermissionState},
    error::{ErrorKind, QrError},
    frame::FrameSource,
};

pub(crate) struct NativeBackend;

const PERMISSION_GRANTED: jint = 0;
const SDK_WITH_RUNTIME_PERMISSIONS: jint = 23;
const REQUEST_CODE: jint = 0x5152;
const POLL_EVERY: Duration = Duration::from_millis(200);
const REQUEST_DEADLINE: Duration = Duration::from_secs(30);
const CAMERA_PERMISSION: &str = "android.permission.CAMERA";

static PROBE: Mutex<()> = Mutex::new(());

fn attached_context() -> Option<ndk_context::AndroidContext> {
    let _probe = PROBE.lock().unwrap_or_else(PoisonError::into_inner);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let probe = catch_unwind(ndk_context::android_context);
    std::panic::set_hook(previous);
    probe.ok()
}

impl From<jni::errors::Error> for QrError {
    fn from(error: jni::errors::Error) -> Self {
        use jni::errors::{Error as Jni, JniError};
        let status = match &error {
            Jni::JniCall(JniError::Other(code)) => Some(i64::from(*code)),
            Jni::ThrowFailed(code) => Some(i64::from(*code)),
            _ => None,
        };
        match status {
            Some(status) => QrError::new(ErrorKind::Backend).with_status(status),
            None => QrError::new(ErrorKind::Backend),
        }
    }
}

fn with_context<R>(
    context: ndk_context::AndroidContext,
    work: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<R, QrError>,
) -> Result<R, QrError> {
    // SAFETY: the VM and the context belong to the runtime that installed them in ndk-context,
    unsafe {
        let vm = JavaVM::from_raw(context.vm().cast());
        vm.attach_current_thread_for_scope(|env| {
            let java_context = JObject::from_raw(env, context.context() as jobject);
            work(env, &java_context)
        })
    }
}

fn sdk_int(env: &mut Env<'_>) -> Result<jint, QrError> {
    Ok(env
        .get_static_field(
            jni_str!("android/os/Build$VERSION"),
            jni_str!("SDK_INT"),
            jni_sig!("I"),
        )?
        .i()?)
}

fn camera_state(env: &mut Env<'_>, context: &JObject<'_>) -> Result<PermissionState, QrError> {
    if sdk_int(env)? < SDK_WITH_RUNTIME_PERMISSIONS {
        return Ok(PermissionState::Granted);
    }
    let permission: JObject<'_> = env.new_string(CAMERA_PERMISSION)?.into();
    let granted = env
        .call_method(
            context,
            jni_str!("checkSelfPermission"),
            jni_sig!("(Ljava/lang/String;)I"),
            &[JValue::Object(&permission)],
        )?
        .i()?;
    Ok(if granted == PERMISSION_GRANTED {
        PermissionState::Granted
    } else {
        PermissionState::Denied
    })
}

fn as_activity(env: &mut Env<'_>, context: &JObject<'_>) -> Result<bool, QrError> {
    if context.as_raw().is_null() {
        return Ok(false);
    }
    let class = env.find_class(jni_str!("android/app/Activity"))?;
    Ok(env.is_instance_of(context, &class)?)
}

fn denied_before(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<bool, QrError> {
    let permission: JObject<'_> = env.new_string(CAMERA_PERMISSION)?.into();
    Ok(env
        .call_method(
            activity,
            jni_str!("shouldShowRequestPermissionRationale"),
            jni_sig!("(Ljava/lang/String;)Z"),
            &[JValue::Object(&permission)],
        )?
        .z()?)
}

fn fire_request(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<(), QrError> {
    let strings = env.find_class(jni_str!("java/lang/String"))?;
    let permission: JObject<'_> = env.new_string(CAMERA_PERMISSION)?.into();
    let permissions = env.new_object_array(1, &strings, permission)?;
    env.call_method(
        activity,
        jni_str!("requestPermissions"),
        jni_sig!("([Ljava/lang/String;I)V"),
        &[JValue::Object(&permissions), JValue::Int(REQUEST_CODE)],
    )?
    .v()?;
    Ok(())
}

enum Asked {
    Answer(PermissionState),
    Pending { denied_before: bool },
}

impl Backend for NativeBackend {
    fn camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async {
            match attached_context() {
                None => Ok(PermissionState::Undetermined),
                Some(context) => with_context(context, camera_state),
            }
        })
    }

    fn request_camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async {
            let Some(context) = attached_context() else {
                return Ok(PermissionState::Undetermined);
            };
            let asked = with_context(context, |env, java| {
                if !as_activity(env, java)? {
                    return Ok(Asked::Answer(PermissionState::Undetermined));
                }
                let state = camera_state(env, java)?;
                if state == PermissionState::Granted {
                    return Ok(Asked::Answer(state));
                }
                fire_request(env, java)?;
                Ok(Asked::Pending {
                    denied_before: denied_before(env, java)?,
                })
            })?;
            match asked {
                Asked::Answer(state) => Ok(state),
                Asked::Pending {
                    denied_before: was_denied,
                } => {
                    let poll = async {
                        loop {
                            tokio::time::sleep(POLL_EVERY).await;
                            let answer = with_context(context, |env, java| {
                                Ok((camera_state(env, java)?, denied_before(env, java)?))
                            })?;
                            match answer {
                                (PermissionState::Granted, _) => {
                                    return Ok(PermissionState::Granted);
                                }
                                (_, denied) if denied && !was_denied => {
                                    return Ok(PermissionState::Denied);
                                }
                                _ => {}
                            }
                        }
                    };
                    match tokio::time::timeout(REQUEST_DEADLINE, poll).await {
                        Ok(answer) => answer,
                        Err(_) => Err(QrError::new(ErrorKind::Timeout)),
                    }
                }
            }
        })
    }

    fn frame_source(&self) -> BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>> {
        Box::pin(async { Ok(None) })
    }
}
