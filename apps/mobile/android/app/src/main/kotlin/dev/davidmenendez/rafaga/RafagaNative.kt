package dev.davidmenendez.rafaga

import android.content.Context

/** Native calls into the Rust core that need Android objects Dart can't pass. */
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
}
