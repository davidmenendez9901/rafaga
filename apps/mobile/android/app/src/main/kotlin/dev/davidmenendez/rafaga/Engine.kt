package dev.davidmenendez.rafaga

import android.content.Context
import android.util.Log
import java.io.File

/**
 * Starts the Rust engine from Kotlin, so the background job works without
 * Flutter (after a reboot, or when the system restarts the job). The paths
 * match `lib/main.dart` (path_provider: support = filesDir, external =
 * getExternalFilesDir(null)).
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
        val data = app.filesDir.path
        val downloads = File(app.getExternalFilesDir(null) ?: app.filesDir, "Downloads").path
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
