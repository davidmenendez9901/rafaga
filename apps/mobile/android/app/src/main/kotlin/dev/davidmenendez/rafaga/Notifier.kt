package dev.davidmenendez.rafaga

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.app.DownloadManager
import org.json.JSONObject

/**
 * Notifications (plan §6b): one channel per event group, so each can be
 * silenced on its own in the system settings.
 */
object Notifier {
    const val PROGRESS_ID = 1
    private const val CH_PROGRESS = "progress"
    private const val CH_COMPLETED = "completed"
    private const val CH_FAILED = "failed"

    /** Notification id for a download's completed/failed event. */
    fun eventId(downloadId: Long) = 1000 + (downloadId % 1_000_000).toInt()

    private fun channels(context: Context): NotificationManager {
        val nm = context.getSystemService(NotificationManager::class.java)
        if (nm.getNotificationChannel(CH_PROGRESS) == null) {
            nm.createNotificationChannels(listOf(
                NotificationChannel(CH_PROGRESS, context.getString(R.string.ch_progress),
                    NotificationManager.IMPORTANCE_LOW),
                NotificationChannel(CH_COMPLETED, context.getString(R.string.ch_completed),
                    NotificationManager.IMPORTANCE_DEFAULT),
                NotificationChannel(CH_FAILED, context.getString(R.string.ch_failed),
                    NotificationManager.IMPORTANCE_DEFAULT),
            ))
        }
        return nm
    }

    private fun openApp(context: Context): PendingIntent = PendingIntent.getActivity(
        context, 0,
        Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    fun progress(context: Context, status: JSONObject): Notification {
        channels(context)
        val active = status.optInt("active")
        val done = status.optLong("downloaded")
        val total = status.optLong("total")
        val title = if (active <= 1) {
            status.optString("first_name").ifEmpty { context.getString(R.string.app_name) }
        } else {
            context.resources.getQuantityString(R.plurals.downloading, active, active)
        }
        val text = buildString {
            append(bytes(done))
            if (total > 0) append(" / ").append(bytes(total))
            val speed = status.optLong("speed")
            if (speed > 0) append(" · ").append(bytes(speed)).append("/s")
        }
        val pct = if (total > 0) (done * 100 / total).toInt().coerceIn(0, 100) else 0
        return Notification.Builder(context, CH_PROGRESS)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(text)
            .setProgress(100, pct, total <= 0)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(Notification.CATEGORY_PROGRESS)
            .setContentIntent(openApp(context))
            .build()
    }

    fun updateProgress(context: Context, status: JSONObject) {
        channels(context).notify(PROGRESS_ID, progress(context, status))
    }

    fun completed(context: Context, id: Long, name: String, path: String) {
        val builder = Notification.Builder(context, CH_COMPLETED)
            .setSmallIcon(android.R.drawable.stat_sys_download_done)
            .setContentTitle(context.getString(R.string.completed))
            .setContentText(name)
            .setAutoCancel(true)
            .setContentIntent(openApp(context))
        openFile(context, id, path)?.let { open ->
            builder.setContentIntent(open)
            builder.addAction(Notification.Action.Builder(
                null, context.getString(R.string.open), open).build())
        }
        if (path.startsWith(Storage.publicDir.path)) {
            // The system's Downloads view, where the Ráfaga folder is.
            val folder = PendingIntent.getActivity(
                context, eventId(id) + 500_000,
                Intent(DownloadManager.ACTION_VIEW_DOWNLOADS)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            builder.addAction(Notification.Action.Builder(
                null, context.getString(R.string.show_in_folder), folder).build())
        }
        channels(context).notify(eventId(id), builder.build())
    }

    fun failed(context: Context, id: Long, name: String, error: String) {
        val retry = PendingIntent.getBroadcast(
            context, eventId(id),
            Intent(context, ActionReceiver::class.java)
                .setAction(ActionReceiver.ACTION_RETRY)
                .putExtra(ActionReceiver.EXTRA_ID, id),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val n = Notification.Builder(context, CH_FAILED)
            .setSmallIcon(android.R.drawable.stat_notify_error)
            .setContentTitle(context.getString(R.string.failed, name))
            .setContentText(error)
            .setStyle(Notification.BigTextStyle().bigText(error))
            .setAutoCancel(true)
            .setContentIntent(openApp(context))
            .addAction(Notification.Action.Builder(
                null, context.getString(R.string.retry), retry).build())
            .build()
        channels(context).notify(eventId(id), n)
    }

    /** Opens the file in another app, through a content URI. */
    private fun openFile(context: Context, id: Long, path: String): PendingIntent? {
        val uri = Storage.uriFor(context, path) ?: return null
        val view = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, Storage.mimeOf(path))
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        return PendingIntent.getActivity(
            context, eventId(id), Intent.createChooser(view, null),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }

    private fun bytes(n: Long): String {
        val units = arrayOf("B", "KiB", "MiB", "GiB", "TiB")
        var v = n.toDouble()
        var i = 0
        while (v >= 1024 && i < units.lastIndex) { v /= 1024; i++ }
        return if (i == 0) "$n B" else if (v >= 100) "%.0f %s".format(v, units[i])
        else "%.1f %s".format(v, units[i])
    }
}
