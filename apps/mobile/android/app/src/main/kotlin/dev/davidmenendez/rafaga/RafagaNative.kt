package dev.davidmenendez.rafaga

import android.content.Context

/** Native calls into the Rust core (see `rust/src/android.rs`). */
object RafagaNative {
    init {
        System.loadLibrary("rafaga_mobile")
    }

    /**
     * Lets the core check HTTPS certificates against the system trust store
     * (rustls-platform-verifier). Must run once before the first download.
     */
    @JvmStatic
    external fun initTls(context: Context)

    /** Starts the shared engine (no-op if Dart already did). Empty string on success. */
    @JvmStatic
    external fun startEngine(dataDir: String, downloadDir: String): String

    /** Starts again what was running when the process stopped; -1 if the engine is off. */
    @JvmStatic
    external fun resumeInterrupted(): Int

    @JvmStatic
    external fun retry(id: Long): Boolean

    /** Pauses running downloads but keeps them to resume; blocks briefly. */
    @JvmStatic
    external fun suspend()

    /** JSON: active, downloaded, total, speed, first_name, items[{id, name, state, error}]. */
    @JvmStatic
    external fun status(): String
}
