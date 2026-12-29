package dev.davidmenendez.rafaga

import android.content.Context
import android.util.Log

/**
 * Starts the Rust engine. Always from Kotlin, before Flutter (MainActivity)
 * or without it (the background job after a reboot), so both use the same
 * storage: files opened through [Storage].
 */
object Engine {
    private var tls = false

    @Synchronized
    fun ensureStarted(context: Context): Boolean {
        val app = context.applicationContext
        if (!tls) {
            RafagaNative.initTls(app)
            tls = true
        }
        Storage.init(app)
        val data = app.filesDir.path
        val downloads = Storage.downloadDir(app).path
        val error = RafagaNative.startEngine(data, downloads)
        if (error.isNotEmpty()) Log.e("Rafaga", "engine did not start: $error")
        return error.isEmpty()
    }

    @Synchronized
    fun initTls(context: Context) {
        if (!tls) {
            RafagaNative.initTls(context.applicationContext)
            tls = true
        }
    }
}
