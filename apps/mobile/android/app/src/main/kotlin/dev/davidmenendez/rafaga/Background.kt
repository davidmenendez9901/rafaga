package dev.davidmenendez.rafaga

import android.app.job.JobInfo
import android.app.job.JobScheduler
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log

/**
 * Keeps downloads running with the app in the background or the screen
 * off. Android 14+: a user-initiated data transfer job (no 6 h cap, kept
 * across reboots). Older versions: a `dataSync` foreground service.
 */
object Background {
    const val JOB_ID = 1

    /** Call while the app is visible (Android only accepts the job then). */
    fun ensure(context: Context) {
        val app = context.applicationContext
        if (Build.VERSION.SDK_INT >= 34) {
            val scheduler = app.getSystemService(JobScheduler::class.java)
            if (scheduler.getPendingJob(JOB_ID) != null) return
            val job = JobInfo.Builder(JOB_ID, ComponentName(app, DownloadJobService::class.java))
                .setUserInitiated(true)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .build()
            val result = scheduler.schedule(job)
            Log.i("Rafaga", "background job scheduled: ${result == JobScheduler.RESULT_SUCCESS}")
        } else {
            app.startForegroundService(Intent(app, DownloadService::class.java))
        }
    }
}
