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
    private const val TAG = "reminder"
    private val ANSWERS = listOf(
        "SNOOZE" to R.string.reminder_snooze,
        "SKIP" to R.string.reminder_skip,
        "DONE" to R.string.reminder_done,
    )
    const val MAINTENANCE_ID = -1L

    /** What a due reminder says. Tests replace it, because they do not have the Rust library. */
    var words: (Context, Long) -> JSONObject? = { context, id -> CoreBridge.reminder(context, zone(), id) }

    /**
     * Shows a reminder at once when it was due and never delivered, for example because the phone was
     * restarting. Returns the IDs of those.
     */
    @Synchronized
    fun replace(
        context: Context,
        alarms: JSONArray,
        refreshDaily: Boolean,
        now: Long = System.currentTimeMillis(),
    ): List<Long> {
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
        if (refreshDaily) {
            val time = now + DAY_MS
            manager.setWindow(AlarmManager.RTC, time, DAY_MS / 24, intentFor(context, MAINTENANCE_ID, WINDOW))
            next[MAINTENANCE_ID] = time
        }
        save(context, next)
        overdue.forEach { show(context, it) }
        return overdue
    }

    /** Shows the reminder for the first of its two alarms only. Call it from a worker thread. */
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

    /** Asks Rust what to show. Call it from a worker thread. */
    private fun show(context: Context, id: Long) {
        val reminder = try {
            words(context, id) ?: return
        } catch (e: CoreBridge.CoreException) {
            // A reminder without words is better than none.
            Log.w("Alarms", "show failed: ${e.message}")
            null
        }
        val manager = context.getSystemService(NotificationManager::class.java)
        createChannel(context, manager)
        val title = context.getString(R.string.reminder_title)
        fun builder() = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
        val notification = builder()
            .setContentIntent(openApp(context))
            .setAutoCancel(true)
            // A locked screen can be read by others, so it shows no plan details.
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setPublicVersion(builder().build())
        if (reminder != null) {
            notification.setContentText("${reminder.getString("title")} · ${reminder.getString("localTime")}")
            for ((answer, text) in ANSWERS) {
                notification.addAction(0, context.getString(text), answerIntent(context, id, answer))
            }
        }
        if (manager.areNotificationsEnabled()) manager.notify(TAG, id.toInt(), notification.build())
    }

    private fun createChannel(context: Context, manager: NotificationManager) = manager.createNotificationChannel(
        NotificationChannel(
            CHANNEL, context.getString(R.string.reminder_channel), NotificationManager.IMPORTANCE_DEFAULT,
        ),
    )

    /** Whether the person can see reminders. A channel that does not exist yet will be on. */
    fun areAllowed(context: Context): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java)
        val importance = manager.getNotificationChannel(CHANNEL)?.importance
        return manager.areNotificationsEnabled() && importance != NotificationManager.IMPORTANCE_NONE
    }

    @Synchronized
    fun rebuild(context: Context) {
        try {
            replace(context, CoreBridge.reminders(context, zone()))
        } catch (e: CoreBridge.CoreException) {
            // The earlier alarms stay in place.
            Log.w("Alarms", "rebuild failed: ${e.message}")
        }
    }

    /** A button of a reminder. After an error the reminder stays, so the person can try again. */
    @Synchronized
    fun answer(context: Context, id: Long, answer: String) {
        try {
            replace(context, CoreBridge.answer(context, zone(), id, answer))
        } catch (e: CoreBridge.CoreException) {
            Log.w("Alarms", "answer failed: ${e.message}")
            // The workout is not in the plan any more.
            if (e.code != "NOT_FOUND") return
        }
        context.getSystemService(NotificationManager::class.java).cancel(TAG, id.toInt())
    }

    private fun replace(context: Context, list: JSONObject) =
        replace(context, list.getJSONArray("alarms"), list.getBoolean("refreshDaily"))

    private fun zone() = TimeZone.getDefault().id

    private fun answerIntent(context: Context, id: Long, answer: String): PendingIntent {
        val intent = Intent(context, ReminderAnswerReceiver::class.java).setData(Uri.parse("$answer:$id"))
        return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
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
        inBackground { if (id == Alarms.MAINTENANCE_ID) Alarms.rebuild(context) else Alarms.deliver(context, id) }
    }
}

/** The buttons of a reminder. */
class ReminderAnswerReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val answer = intent.data?.scheme ?: return
        val id = intent.data?.schemeSpecificPart?.toLongOrNull() ?: return
        inBackground {
            Alarms.answer(context, id, answer)
            FitnessWidget.read(context)
        }
    }
}

/** Restart, app update, and time or time-zone changes make the old list wrong. */
class RescheduleReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        inBackground {
            Alarms.rebuild(context)
            // Both ended the recording of an open run.
            if (intent.action == Intent.ACTION_BOOT_COMPLETED || intent.action == Intent.ACTION_MY_PACKAGE_REPLACED) {
                RecordingService.showInterrupted(context)
            }
            FitnessWidget.read(context)
        }
    }
}

internal fun BroadcastReceiver.inBackground(work: () -> Unit) {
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
