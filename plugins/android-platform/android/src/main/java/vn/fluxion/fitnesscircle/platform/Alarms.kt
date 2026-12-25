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
    private const val WINDOW = "window"
    private const val IDLE = "idle"
    const val MAINTENANCE_ID = -1L

    @Synchronized
    fun replace(context: Context, alarms: JSONArray) {
        val manager = context.getSystemService(AlarmManager::class.java)
        val saved = context.getSharedPreferences("alarms", Context.MODE_PRIVATE)
        for (id in saved.getStringSet("ids", emptySet()).orEmpty()) {
            cancel(context, manager, id.toLong())
        }
        val ids = mutableSetOf<String>()
        for (i in 0 until alarms.length()) {
            val alarm = alarms.getJSONObject(i)
            val id = alarm.getLong("alarmId")
            val time = alarm.getLong("fireAtMs")
            manager.setWindow(AlarmManager.RTC_WAKEUP, time, WINDOW_MS, intentFor(context, id, WINDOW))
            manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, intentFor(context, id, IDLE))
            ids += id.toString()
        }
        // Extends the list when the app is not opened for a long time.
        if (ids.isNotEmpty()) {
            val next = System.currentTimeMillis() + DAY_MS
            manager.setWindow(AlarmManager.RTC, next, DAY_MS / 24, intentFor(context, MAINTENANCE_ID, WINDOW))
            ids += MAINTENANCE_ID.toString()
        }
        saved.edit().putStringSet("ids", ids).commit()
    }

    /** True for the first alarm of a reminder only. */
    @Synchronized
    fun claim(context: Context, id: Long): Boolean {
        val saved = context.getSharedPreferences("alarms", Context.MODE_PRIVATE)
        val ids = saved.getStringSet("ids", emptySet()).orEmpty()
        if (id.toString() !in ids) return false
        cancel(context, context.getSystemService(AlarmManager::class.java), id)
        saved.edit().putStringSet("ids", ids - id.toString()).commit()
        return true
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
        if (!Alarms.claim(context, id)) return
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

    private companion object {
        const val CHANNEL = "reminders"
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
