package dev.davidmenendez.rafaga

import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

/** Foreground service for Android 8–13 (see [Background]). */
class DownloadService : Service() {
    private var monitor: Monitor? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (!Engine.ensureStarted(this)) {
            stopSelf()
            return START_NOT_STICKY
        }
        RafagaNative.resumeInterrupted()
        if (monitor == null) {
            val m = Monitor(this) {
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
            }
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(Notifier.PROGRESS_ID, m.notification(),
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
            } else {
                startForeground(Notifier.PROGRESS_ID, m.notification())
            }
            monitor = m
            m.start()
        }
        return START_STICKY
    }

    override fun onDestroy() {
        monitor?.stop()
        monitor = null
        super.onDestroy()
    }
}
