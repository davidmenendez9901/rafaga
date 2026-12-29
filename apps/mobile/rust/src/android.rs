//! Android-only glue that Dart can't do: HTTPS certificate checks go through
//! the system trust store (`rustls-platform-verifier`), which needs the
//! app's `Context` once. `MainActivity` calls `RafagaNative.initTls` before
//! Flutter starts the engine.

use jni::EnvUnowned;
use jni::objects::{JClass, JObject};

/// `dev.davidmenendez.rafaga.RafagaNative.initTls(Context)`.
// The JVM finds native methods by their exact symbol name, so the name must
// not be mangled; `no_mangle` counts as unsafe code for the lint.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_davidmenendez_rafaga_RafagaNative_initTls<'caller>(
    mut env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    context: JObject<'caller>,
) {
    env.with_env(|env| -> Result<(), jni::errors::Error> {
        rustls_platform_verifier::android::init_with_env(env, context)
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}
