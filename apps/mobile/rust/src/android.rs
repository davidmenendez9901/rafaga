//! Android-only glue that Dart can't do, called from Kotlin
//! (`RafagaNative`):
//!
//! - HTTPS certificate checks go through the system trust store
//!   (`rustls-platform-verifier`), which needs the app's `Context` once.
//! - The background job runs without Flutter (after a reboot, or when the
//!   system restarts the job), so it starts the engine and reads its state
//!   itself. It is the same process-wide engine Dart uses ([`mobile::init`]
//!   is idempotent).
//!
//! The JVM finds native methods by their exact symbol name, so the names
//! must not be mangled; `no_mangle` counts as unsafe code for the lint.
#![allow(unsafe_code)]

use jni::EnvUnowned;
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObject, JString};
use jni::sys::jint;

use crate::mobile::{self, MobileConfig};

/// `RafagaNative.initTls(Context)`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_davidmenendez_rafaga_RafagaNative_initTls<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        rustls_platform_verifier::android::init_with_env(env, context)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `RafagaNative.startEngine(dataDir, downloadDir): String` — empty on
/// success, otherwise the error. Settings saved by the app win over the
/// defaults passed here.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_davidmenendez_rafaga_RafagaNative_startEngine<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    data_dir: JString<'caller>,
    download_dir: JString<'caller>,
) -> JString<'caller> {
    env.with_env(|env| -> Result<JString<'caller>, jni::errors::Error> {
        let result = mobile::init(MobileConfig {
            data_dir: data_dir.try_to_string(env)?,
            download_dir: download_dir.try_to_string(env)?,
            connections: 16,
            max_concurrent: 3,
        });
        JString::from_str(env, result.err().unwrap_or_default())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `RafagaNative.resumeInterrupted(): Int` — downloads started again, or
/// -1 when the engine is not running.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_davidmenendez_rafaga_RafagaNative_resumeInterrupted<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> jint {
    mobile::global()
        .and_then(|m| m.resume_interrupted())
        .map_or(-1, |n| jint::try_from(n).unwrap_or(jint::MAX))
}

/// `RafagaNative.retry(id: Long): Boolean`, for the notification's Retry.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_davidmenendez_rafaga_RafagaNative_retry<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: jni::sys::jlong,
) -> jni::sys::jboolean {
    mobile::global().and_then(|m| m.resume(id)).is_ok()
}

/// `RafagaNative.status(): String` — JSON with the totals for the job's
/// notification and every download's state, so Kotlin can tell when one
/// completes or fails.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_davidmenendez_rafaga_RafagaNative_status<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) -> JString<'caller> {
    env.with_env(|env| -> Result<JString<'caller>, jni::errors::Error> {
        let json = mobile::global()
            .and_then(|m| m.status_json())
            .unwrap_or_default();
        JString::from_str(env, json)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `RafagaNative.suspend()`: the background job was stopped by the system.
/// Blocks until running downloads have saved their progress (call it off
/// the main thread).
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_davidmenendez_rafaga_RafagaNative_suspend<'caller>(
    _env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
) {
    if let Ok(m) = mobile::global() {
        m.suspend();
    }
}
