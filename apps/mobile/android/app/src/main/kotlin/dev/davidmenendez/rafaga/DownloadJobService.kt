package dev.davidmenendez.rafaga

import android.app.job.JobParameters
import android.app.job.JobService
import android.util.Log

/** Android 14+ user-initiated data transfer job (see [Background]). */
class DownloadJobService : JobService() {
    private var monitor: Monitor? = null

    override fun onStartJob(params: JobParameters): Boolean {
        if (!Engine.ensureStarted(this)) return false
        val resumed = RafagaNative.resumeInterrupted()
        Log.i("Rafaga", "background job started, resumed $resumed")
        val m = Monitor(this) { jobFinished(params, false) }
        // Required within a few seconds for a user-initiated job.
        setNotification(
            params,
            Notifier.PROGRESS_ID,
            m.notification(),
            JOB_END_NOTIFICATION_POLICY_REMOVE,
        )
        monitor = m
        m.start()
        return true
    }

    /**
     * The system stops the job (network lost, user stopped it from the task
     * manager, quota). Downloads stay wanted, so the next start resumes them.
     */
    override fun onStopJob(params: JobParameters): Boolean {
        Log.i("Rafaga", "background job stopped: ${params.stopReason}")
        monitor?.stop()
        monitor = null
        // Off the main thread: pausing waits for downloads to save progress.
        Thread { RafagaNative.suspend() }.start()
        return true
    }
}
