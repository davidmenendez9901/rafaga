package dev.davidmenendez.rafaga

import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/** The notifications' Retry button. */
class ActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != ACTION_RETRY) return
        val id = intent.getLongExtra(EXTRA_ID, -1)
        context.getSystemService(NotificationManager::class.java)
            .cancel(Notifier.eventId(id))
        if (!Engine.ensureStarted(context) || !RafagaNative.retry(id)) return
        // A tap on a notification lets the app start the job from the background.
        Background.ensure(context)
    }

    companion object {
        const val ACTION_RETRY = "dev.davidmenendez.rafaga.RETRY"
        const val EXTRA_ID = "id"
    }
}
