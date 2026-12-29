package dev.davidmenendez.rafaga

import android.content.Context
import android.os.Handler
import android.os.Looper
import org.json.JSONObject

/**
 * Polls the engine once a second for the background job or service:
 * updates the progress notification, posts one when a download completes
 * or fails, and calls [onIdle] once nothing is left to download.
 */
class Monitor(
    private val context: Context,
    private val onIdle: () -> Unit,
) {
    private val handler = Handler(Looper.getMainLooper())
    private val states = HashMap<Long, String>()
    private var idleTicks = 0
    private var stopped = false

    fun start() {
        stopped = false
        handler.post(tick)
    }

    fun stop() {
        stopped = true
        handler.removeCallbacks(tick)
    }

    /** Current notification, for the job's `setNotification` / `startForeground`. */
    fun notification() = Notifier.progress(context, read())

    private fun read(): JSONObject = try {
        JSONObject(RafagaNative.status().ifEmpty { "{}" })
    } catch (e: Exception) {
        JSONObject()
    }

    private val tick = object : Runnable {
        override fun run() {
            if (stopped) return
            val status = read()
            val items = status.optJSONArray("items")
            if (items != null) {
                for (i in 0 until items.length()) {
                    val it = items.getJSONObject(i)
                    val id = it.getLong("id")
                    val state = it.getString("state")
                    val before = states.put(id, state)
                    val wasRunning = before == "downloading" || before == "queued"
                    if (wasRunning && state == "completed") {
                        Notifier.completed(context, id, it.getString("name"), it.optString("path"))
                    } else if (wasRunning && state == "failed") {
                        Notifier.failed(context, id, it.getString("name"), it.optString("error"))
                    }
                }
            }
            if (status.optInt("active") > 0) {
                idleTicks = 0
                Notifier.updateProgress(context, status)
            } else if (RafagaNative.resumeInterrupted() > 0) {
                // A stop and a quick restart can cross: the previous job's
                // suspend lands after this job's first resume. Pick them up.
                idleTicks = 0
            } else if (++idleTicks >= 2) {
                // Two quiet ticks: nothing was just about to start.
                stopped = true
                onIdle()
                return
            }
            handler.postDelayed(this, 1000)
        }
    }
}
