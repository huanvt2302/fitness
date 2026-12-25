package vn.fluxion.fitnesscircle.platform

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.core.app.NotificationCompat
import java.util.TimeZone
import org.json.JSONArray
import org.json.JSONObject

/**
 * Keeps Android's alarms equal to the last list from Rust.
 *
 * Each reminder has two alarms. `setWindow` is on time while the phone is in use, but waits while it sleeps
 * deeply. `setAndAllowWhileIdle` works in deep sleep, but may be later. The first one to arrive counts.
 */
internal object Alarms {
    private const val WINDOW_MS = 10 * 60 * 1000L
    private const val DAY_MS = 24 * 60 * 60 * 1000L
    private const val CHANNEL = "reminders"
    private const val WINDOW = "window"
    private const val IDLE = "idle"
    const val MAINTENANCE_ID = -1L

    /**
     * Shows a reminder at once when it was due and never delivered, for example because the phone was
     * restarting. Returns the IDs of those.
     */
    @Synchronized
    fun replace(context: Context, alarms: JSONArray, now: Long = System.currentTimeMillis()): List<Long> {
        val manager = context.getSystemService(AlarmManager::class.java)
        val waiting = load(context)
        waiting.keys.forEach { cancel(context, manager, it) }
        val next = mutableMapOf<Long, Long>()
        val overdue = mutableListOf<Long>()
        for (i in 0 until alarms.length()) {
            val alarm = alarms.getJSONObject(i)
            val id = alarm.getLong("alarmId")
            val time = alarm.getLong("fireAtMs")
            if (time > now) {
                manager.setWindow(AlarmManager.RTC_WAKEUP, time, WINDOW_MS, intentFor(context, id, WINDOW))
                manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, intentFor(context, id, IDLE))
                next[id] = time
            } else if ((waiting[id] ?: Long.MAX_VALUE) <= now) {
                overdue += id
            }
        }
        // Extends the list when the app is not opened for a long time.
        if (next.isNotEmpty()) {
            val time = now + DAY_MS
            manager.setWindow(AlarmManager.RTC, time, DAY_MS / 24, intentFor(context, MAINTENANCE_ID, WINDOW))
            next[MAINTENANCE_ID] = time
        }
        save(context, next)
        overdue.forEach { show(context, it) }
        return overdue
    }

    /** Shows the reminder for the first of its two alarms only. */
    @Synchronized
    fun deliver(context: Context, id: Long) {
        val waiting = load(context)
        if (id !in waiting) return
        cancel(context, context.getSystemService(AlarmManager::class.java), id)
        save(context, waiting - id)
        show(context, id)
    }

    private fun load(context: Context): Map<Long, Long> =
        preferences(context).getStringSet("waiting", emptySet()).orEmpty().associate {
            it.substringBefore(':').toLong() to it.substringAfter(':').toLong()
        }

    private fun save(context: Context, waiting: Map<Long, Long>) {
        preferences(context).edit().putStringSet("waiting", waiting.map { "${it.key}:${it.value}" }.toSet()).commit()
    }

    private fun preferences(context: Context) = context.getSharedPreferences("alarms", Context.MODE_PRIVATE)

    private fun show(context: Context, id: Long) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                CHANNEL, context.getString(R.string.reminder_channel), NotificationManager.IMPORTANCE_DEFAULT,
            ),
        )
        // Shows no plan details, because a locked screen can be read by others.
        val notification = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(context.getString(R.string.reminder_title))
            .setContentIntent(openApp(context))
            .setAutoCancel(true)
            .build()
        if (manager.areNotificationsEnabled()) manager.notify("reminder", id.toInt(), notification)
    }

    fun rebuild(context: Context) {
        try {
            replace(context, CoreBridge.reminders(context, TimeZone.getDefault().id).getJSONArray("alarms"))
        } catch (e: CoreBridge.CoreException) {
            // The earlier alarms stay in place.
            Log.w("Alarms", "rebuild failed: ${e.message}")
        }
    }

    private fun cancel(context: Context, manager: AlarmManager, id: Long) {
        for (kind in listOf(WINDOW, IDLE)) manager.cancel(intentFor(context, id, kind))
    }

    private fun intentFor(context: Context, id: Long, kind: String): PendingIntent {
        val intent = Intent(context, AlarmReceiver::class.java).setData(Uri.parse("$kind:$id"))
        return PendingIntent.getBroadcast(
            context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }
}

class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.data?.schemeSpecificPart?.toLongOrNull() ?: return
        if (id == Alarms.MAINTENANCE_ID) return inBackground { Alarms.rebuild(context) }
        Alarms.deliver(context, id)
    }
}

/** Restart, app update, and time or time-zone changes make the old list wrong. */
class RescheduleReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        inBackground { Alarms.rebuild(context) }
    }
}

private fun BroadcastReceiver.inBackground(work: () -> Unit) {
    val pending = goAsync()
    Thread {
        try {
            work()
        } finally {
            pending.finish()
        }
    }.start()
}

internal fun openApp(context: Context): PendingIntent? =
    context.packageManager.getLaunchIntentForPackage(context.packageName)?.let {
        PendingIntent.getActivity(context, 0, it, PendingIntent.FLAG_IMMUTABLE)
    }

internal fun JSONObject.stringOrNull(name: String): String? = if (isNull(name)) null else getString(name)
