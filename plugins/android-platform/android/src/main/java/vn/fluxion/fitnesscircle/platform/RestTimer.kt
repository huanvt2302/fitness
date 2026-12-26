package vn.fluxion.fitnesscircle.platform

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import androidx.core.app.NotificationCompat

/**
 * The rest between two sets: Android draws the countdown, so nothing has to run meanwhile.
 *
 * Two alarms end it. The exact one works only while this process lives, the other one also after it ended, but
 * it may be later. The first one to arrive counts.
 */
internal object RestTimer {
    private const val RUNNING = "rest_running"
    private const val OVER = "rest_over"
    private const val TAG = "rest"
    private const val LATE_MS = 10 * 60 * 1000L
    private const val OVER_SHOWN_MS = 60 * 1000L
    private const val END = "end"
    private var exact: AlarmManager.OnAlarmListener? = null

    /** When the current rest ends. Unknown after the process ended. */
    private var currentEnd: Long? = null

    @Synchronized
    fun show(context: Context, seconds: Int) {
        val manager = context.getSystemService(AlarmManager::class.java)
        cancelAlarms(context, manager)
        val end = SystemClock.elapsedRealtime() + seconds * 1000L
        currentEnd = end
        notify(context, RUNNING, R.string.rest_running_channel, NotificationManager.IMPORTANCE_LOW) {
            setContentTitle(context.getString(R.string.rest_running))
            setWhen(System.currentTimeMillis() + seconds * 1000L)
            setUsesChronometer(true)
            setChronometerCountDown(true)
            setOngoing(true)
            setSilent(true)
        }
        val listener = AlarmManager.OnAlarmListener { over(context, end) }
        exact = listener
        val mainThread = Handler(Looper.getMainLooper())
        manager.setExact(AlarmManager.ELAPSED_REALTIME_WAKEUP, end, "rest", listener, mainThread)
        manager.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, end, intent(context, end))
    }

    @Synchronized
    fun hide(context: Context) {
        cancelAlarms(context, context.getSystemService(AlarmManager::class.java))
        context.getSystemService(NotificationManager::class.java).cancel(TAG, 0)
    }

    @Synchronized
    fun over(context: Context, end: Long) {
        // An alarm of an earlier rest was already on its way.
        if (currentEnd != null && currentEnd != end) return
        hide(context)
        if (SystemClock.elapsedRealtime() - end > LATE_MS) return
        if (!isHeard(context)) vibrate(context)
        notify(context, OVER, R.string.rest_over_channel, NotificationManager.IMPORTANCE_HIGH) {
            setContentTitle(context.getString(R.string.rest_over))
            setAutoCancel(true)
            setTimeoutAfter(OVER_SHOWN_MS)
            setCategory(Notification.CATEGORY_ALARM)
        }
    }

    /** False after the person refused notifications, or turned off this kind. */
    private fun isHeard(context: Context): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java)
        val importance = manager.getNotificationChannel(OVER)?.importance
        return manager.areNotificationsEnabled() && importance != NotificationManager.IMPORTANCE_NONE
    }

    /** Android allows it below version 13 only while the app is in front. */
    private fun vibrate(context: Context) {
        val vibrator = context.getSystemService(Vibrator::class.java) ?: return
        val twice = VibrationEffect.createWaveform(longArrayOf(0, 400, 200, 400), -1)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            vibrator.vibrate(twice, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_ALARM))
        } else {
            vibrator.vibrate(twice)
        }
    }

    /** The texts name no exercise and no weight, so a locked screen may show them. */
    private fun notify(
        context: Context,
        channel: String,
        name: Int,
        importance: Int,
        fill: NotificationCompat.Builder.() -> Unit,
    ) {
        val manager = context.getSystemService(NotificationManager::class.java)
        val described = NotificationChannel(channel, context.getString(name), importance)
        if (channel == OVER) described.enableVibration(true)
        manager.createNotificationChannel(described)
        val notification = NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentIntent(openApp(context))
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .apply(fill)
            .build()
        if (manager.areNotificationsEnabled()) manager.notify(TAG, 0, notification)
    }

    private fun cancelAlarms(context: Context, manager: AlarmManager) {
        exact?.let(manager::cancel)
        exact = null
        currentEnd = null
        manager.cancel(intent(context, 0))
    }

    private fun intent(context: Context, end: Long): PendingIntent = PendingIntent.getBroadcast(
        context,
        0,
        Intent(context, RestReceiver::class.java).putExtra(END, end),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )

    fun deliver(context: Context, intent: Intent) = over(context, intent.getLongExtra(END, 0))
}

class RestReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = RestTimer.deliver(context, intent)
}
