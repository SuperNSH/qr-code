use std::{future::Future, time::Duration};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use tokio::{task::yield_now, time::sleep};

use crate::error::{ErrorKind, QrError};

const ANSWER_WAIT: Duration = Duration::from_secs(300);

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, QrError> + Send + 'static,
) -> Result<T, QrError> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        return runtime
            .spawn_blocking(work)
            .await
            .unwrap_or_else(|_| Err(QrError::new(ErrorKind::Backend)));
    }
    work()
}

#[cfg_attr(
    not(any(
        target_vendor = "apple",
        target_os = "android",
        target_os = "linux",
        target_os = "windows",
        target_arch = "wasm32"
    )),
    allow(dead_code)
)]
pub(crate) async fn answer<F: Future>(future: F) -> Result<F::Output, QrError> {
    tokio::select! {
        answer = future => Ok(answer),
        () = sleep(ANSWER_WAIT) => Err(QrError::new(ErrorKind::Timeout)),
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn sleep(duration: Duration) {
    use wasm_bindgen::{JsCast, JsValue};

    let millis = i32::try_from(duration.as_millis()).unwrap_or(i32::MAX);
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let global = js_sys::global();
        let timer = js_sys::Reflect::get(&global, &JsValue::from_str("setTimeout"))
            .ok()
            .and_then(|value| value.dyn_into::<js_sys::Function>().ok());
        let started =
            timer.is_some_and(|timer| timer.call2(&global, &resolve, &millis.into()).is_ok());
        if !started {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

#[cfg(target_arch = "wasm32")]
pub(crate) async fn yield_now() {
    sleep(Duration::ZERO).await;
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_question_nobody_answers_times_out() {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(async {
                tokio::time::pause();
                let error = answer(std::future::pending::<()>()).await.unwrap_err();
                assert_eq!(error.kind(), ErrorKind::Timeout);
                assert_eq!(answer(std::future::ready(7)).await, Ok(7));
            });
    }
}
