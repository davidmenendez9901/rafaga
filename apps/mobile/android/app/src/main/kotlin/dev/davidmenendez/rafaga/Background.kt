package dev.davidmenendez.rafaga

import android.app.job.JobInfo
import android.app.job.JobScheduler
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.os.Build
import android.util.Log

/**
 * Keeps downloads running with the app in the background or the screen
 * off. Android 14+: a user-initiated data transfer job (no 6 h cap, kept
 * across reboots), whose constraints carry the Wi-Fi-only and
 * charging-only settings. Older versions: a `dataSync` foreground service.
 */
object Background {
    const val JOB_ID = 1
    private const val PREFS = "background"
    private const val WIFI_ONLY = "wifiOnly"
    private const val CHARGING_ONLY = "chargingOnly"

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /** The settings only apply where the job has constraints (Android 14+). */
    val conditionsSupported get() = Build.VERSION.SDK_INT >= 34

    fun wifiOnly(context: Context) = prefs(context).getBoolean(WIFI_ONLY, false)
    fun chargingOnly(context: Context) = prefs(context).getBoolean(CHARGING_ONLY, false)

    /** Saves the settings and reschedules the job with the new constraints. */
    fun setConditions(context: Context, wifiOnly: Boolean, chargingOnly: Boolean) {
        prefs(context).edit()
            .putBoolean(WIFI_ONLY, wifiOnly)
            .putBoolean(CHARGING_ONLY, chargingOnly)
            .apply()
        if (Build.VERSION.SDK_INT >= 34) {
            val scheduler = context.getSystemService(JobScheduler::class.java)
            if (scheduler.getPendingJob(JOB_ID) != null) {
                // The running job stops (its downloads are suspended, still
                // wanted); the new one resumes them when allowed.
                scheduler.cancel(JOB_ID)
                if (!ensure(context)) Log.e("Rafaga", "background job not rescheduled")
            }
        }
    }

    /** Whether downloads may run right now under the user's settings. */
    fun conditionsMet(context: Context): Boolean {
        val app = context.applicationContext
        if (!conditionsSupported) return true
        if (wifiOnly(app)) {
            val cm = app.getSystemService(ConnectivityManager::class.java)
            val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
            if (!caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)) return false
        }
        if (chargingOnly(app)) {
            val battery = app.getSystemService(BatteryManager::class.java)
            if (!battery.isCharging) return false
        }
        return true
    }

    /**
     * Call while the app is visible (Android only accepts the job then).
     * Returns whether the job (or service) is in place.
     */
    fun ensure(context: Context): Boolean {
        val app = context.applicationContext
        if (Build.VERSION.SDK_INT >= 34) {
            val scheduler = app.getSystemService(JobScheduler::class.java)
            var ok = true
            if (scheduler.getPendingJob(JOB_ID) == null) {
                val job = JobInfo.Builder(JOB_ID, ComponentName(app, DownloadJobService::class.java))
                    .setUserInitiated(true)
                    .setRequiredNetworkType(
                        if (wifiOnly(app)) JobInfo.NETWORK_TYPE_UNMETERED else JobInfo.NETWORK_TYPE_ANY,
                    )
                    .setRequiresCharging(chargingOnly(app))
                    .setPersisted(true)
                    .build()
                ok = try {
                    scheduler.schedule(job) == JobScheduler.RESULT_SUCCESS
                } catch (e: RuntimeException) {
                    Log.e("Rafaga", "background job refused", e)
                    false
                }
                Log.i("Rafaga", "background job scheduled: $ok")
            }
            // A download started in the app (add, resume) runs at once; if
            // the settings say not now, it waits for the job instead.
            if (!conditionsMet(app)) {
                Log.i("Rafaga", "waiting for Wi-Fi or charging")
                Thread { RafagaNative.suspend() }.start()
            }
            return ok
        } else {
            // Android 8-13: the foreground service has no constraints, so
            // the app hides the Wi-Fi-only and charging-only settings.
            app.startForegroundService(Intent(app, DownloadService::class.java))
            return true
        }
    }
}
