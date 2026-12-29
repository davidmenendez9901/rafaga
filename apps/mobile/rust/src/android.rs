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
//! - Download files: Android 10+ saves to the shared Downloads folder
//!   through MediaStore, which hands out file descriptors, not paths.
//!   [`KotlinFiles`] asks `dev.davidmenendez.rafaga.Storage` for them.
//!
//! The JVM finds native methods by their exact symbol name, so the names
//! must not be mangled; `no_mangle` counts as unsafe code for the lint.
#![allow(unsafe_code)]

use std::io;
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::Path;
use std::sync::Arc;

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::jint;
use jni::{EnvUnowned, JavaVM, jni_sig, jni_str};

use crate::fd::{FdBackend, FdOpener};
use crate::mobile::{self, MobileConfig};

/// Download targets opened by Kotlin's `Storage` object: MediaStore entries
/// for the shared Downloads folder, plain files elsewhere. Engine threads
/// attach to the JVM to call it; the class is resolved once on a Java
/// thread, because native threads can't find app classes by name.
struct KotlinFiles {
    vm: JavaVM,
    class: Global<JClass<'static>>,
}

fn io_err(e: jni::errors::Error) -> io::Error {
    io::Error::other(e.to_string())
}

impl KotlinFiles {
    fn call_path<T>(
        &self,
        path: &Path,
        f: impl FnOnce(&mut jni::Env, &Global<JClass<'static>>, &JString) -> jni::errors::Result<T>,
    ) -> io::Result<T> {
        let path = path.to_string_lossy();
        self.vm
            .attach_current_thread(|env| -> jni::errors::Result<T> {
                let s = JString::from_str(env, path.as_ref())?;
                f(env, &self.class, &s)
            })
            .map_err(io_err)
    }
}

impl FdOpener for KotlinFiles {
    fn open(&self, path: &Path) -> io::Result<OwnedFd> {
        let fd = self.call_path(path, |env, class, s| {
            env.call_static_method(
                class,
                jni_str!("open"),
                jni_sig!("(Ljava/lang/String;)I"),
                &[JValue::Object(s)],
            )?
            .i()
        })?;
        if fd < 0 {
            return Err(io::Error::other(format!(
                "Android could not open {}",
                path.display()
            )));
        }
        // SAFETY: `Storage.open` returns a descriptor it detached from its
        // ParcelFileDescriptor; nothing else owns or closes it.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    fn exists(&self, path: &Path) -> bool {
        self.call_path(path, |env, class, s| {
            env.call_static_method(
                class,
                jni_str!("exists"),
                jni_sig!("(Ljava/lang/String;)Z"),
                &[JValue::Object(s)],
            )?
            .z()
        })
        .unwrap_or(false)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        let ok = self.call_path(path, |env, class, s| {
            env.call_static_method(
                class,
                jni_str!("remove"),
                jni_sig!("(Ljava/lang/String;)Z"),
                &[JValue::Object(s)],
            )?
            .z()
        })?;
        if ok {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "could not delete {}",
                path.display()
            )))
        }
    }

    fn available_space(&self, dir: &Path) -> io::Result<u64> {
        let n = self.call_path(dir, |env, class, s| {
            env.call_static_method(
                class,
                jni_str!("availableSpace"),
                jni_sig!("(Ljava/lang/String;)J"),
                &[JValue::Object(s)],
            )?
            .j()
        })?;
        Ok(u64::try_from(n).unwrap_or(0))
    }
}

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
        let class = env.find_class(jni_str!("dev/davidmenendez/rafaga/Storage"))?;
        let files = KotlinFiles {
            vm: env.get_java_vm()?,
            class: env.new_global_ref(class)?,
        };
        let result = mobile::init_with(
            MobileConfig {
                data_dir: data_dir.try_to_string(env)?,
                download_dir: download_dir.try_to_string(env)?,
                connections: 16,
                max_concurrent: 3,
            },
            Arc::new(FdBackend::new(Arc::new(files))),
        );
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
