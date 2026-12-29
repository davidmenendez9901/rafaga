package dev.davidmenendez.rafaga

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build

/**
 * After a reboot on Android 8–13, restarts the foreground service so
 * interrupted downloads continue. Android 14+ needs nothing here: the
 * persisted job comes back by itself.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED || Build.VERSION.SDK_INT >= 34) return
        context.startForegroundService(Intent(context, DownloadService::class.java))
    }
}
