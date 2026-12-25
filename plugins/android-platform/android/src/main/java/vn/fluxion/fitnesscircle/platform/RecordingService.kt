package vn.fluxion.fitnesscircle.platform

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import android.text.format.DateUtils
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.location.LocationListenerCompat
import androidx.core.location.LocationManagerCompat
import androidx.core.location.LocationRequestCompat
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

/** Passes GPS samples to Rust while a run is open. Rust owns the run; this class owns no totals. */
class RecordingService : Service() {
    private lateinit var thread: HandlerThread
    private lateinit var worker: Handler
    private lateinit var notifications: NotificationManager
    private var sessionId: String? = null
    private var listening = false
    private lateinit var wakeLock: PowerManager.WakeLock

    /** What the last notification said, except its running numbers. */
    private var shown: Triple<String, Boolean, Boolean>? = null
    private var shownAtMs = 0L
    private var lastRun: JSONObject? = null
    private var failures = 0

    private val listener = object : LocationListenerCompat {
        override fun onLocationChanged(location: Location) = append(listOf(location))
        override fun onLocationChanged(locations: List<Location>) = append(locations)
    }

    private val heartbeat = object : Runnable {
        override fun run() {
            append(emptyList())
            if (sessionId != null) worker.postDelayed(this, HEARTBEAT_MS)
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        Crashes.watch(this)
        thread = HandlerThread("recording").apply { start() }
        worker = Handler(thread.looper)
        notifications = getSystemService(NotificationManager::class.java)
        createChannel(this)
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "fitnesscircle:recording")
        wakeLock.setReferenceCounted(false)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent == null) {
            // Android recreated the service. Location is not allowed again until the user opens the app.
            worker.post { showInterrupted(applicationContext) }
            stopSelf()
            return START_NOT_STICKY
        }
        when (intent.action) {
            ACTION_START -> {
                val type = ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
                try {
                    ServiceCompat.startForeground(this, NOTIFICATION_ID, notification(this, null), type)
                } catch (e: RuntimeException) {
                    // The permission was withdrawn or the app is not visible any more. The core notices the silence.
                    Log.w(TAG, "no foreground: ${e.javaClass.simpleName}")
                    stopSelf()
                    return START_NOT_STICKY
                }
                notifications.cancel(INTERRUPTED_ID)
                val id = intent.getStringExtra(EXTRA_SESSION)
                worker.post {
                    sessionId = id
                    shown = null
                    failures = 0
                    worker.removeCallbacks(heartbeat)
                    heartbeat.run()
                }
            }
            ACTION_REFRESH -> onRun(startId) { append(emptyList()) }
            ACTION_PAUSE -> onRun(startId) { command("PAUSE") }
            ACTION_RESUME -> onRun(startId) { command("RESUME") }
            ACTION_FINISH -> onRun(startId) {
                command("FINISH")
                FitnessWidget.read(this)
            }
        }
        return START_STICKY
    }

    /** Without a run this service was started for nothing and ends again. */
    private fun onRun(startId: Int, work: () -> Unit) {
        worker.post { if (sessionId == null) stopSelf(startId) else work() }
    }

    override fun onDestroy() {
        worker.post {
            stopListening()
            wakeLock.release()
        }
        thread.quitSafely()
        super.onDestroy()
    }

    private fun append(locations: List<Location>) = withRun { id ->
        CoreBridge.append(this, id, JSONArray(locations.map(::toJson)).toString())
    }

    private fun command(name: String) = withRun { id -> CoreBridge.command(this, id, name) }

    private fun withRun(call: (String) -> JSONObject) {
        val id = sessionId ?: return
        try {
            val run = call(id)
            failures = 0
            follow(run)
        } catch (e: CoreBridge.CoreException) {
            Log.w(TAG, "core refused: ${e.code}")
            // The run was finished or discarded in the app. Other errors are tried again with the next sample.
            if (e.code == "NOT_FOUND") return finish()
            failures += 1
            show(lastRun ?: return)
        }
    }

    private fun follow(run: JSONObject) {
        when (run.getString("state")) {
            "RECORDING" -> {
                // Without it nothing wakes the phone in a tunnel, and the run would look abandoned.
                wakeLock.acquire(WAKE_MS)
                listen()
            }
            "PAUSED" -> {
                stopListening()
                wakeLock.release()
            }
            else -> return finish()
        }
        show(run)
    }

    /** At once when something else than a number changed. Android counts the time by itself. */
    private fun show(run: JSONObject) {
        lastRun = run
        val saving = failures < MAX_FAILURES
        val now = Triple(run.getString("state"), run.getBoolean("hasSignal"), saving)
        if (now == shown && SystemClock.elapsedRealtime() - shownAtMs < NOTIFY_MS) return
        shown = now
        shownAtMs = SystemClock.elapsedRealtime()
        notifications.notify(NOTIFICATION_ID, notification(this, run, saving))
    }

    /** No batching: some devices accept it and then deliver nothing, as the emulator does. */
    @SuppressLint("MissingPermission") // Checked before the service starts; withdrawal stops the process.
    private fun listen() {
        if (listening) return
        val request = LocationRequestCompat.Builder(INTERVAL_MS)
            .setQuality(LocationRequestCompat.QUALITY_HIGH_ACCURACY)
            .build()
        val manager = getSystemService(LocationManager::class.java)
        LocationManagerCompat.requestLocationUpdates(
            manager, LocationManager.GPS_PROVIDER, request, listener, thread.looper,
        )
        listening = true
    }

    private fun stopListening() {
        if (!listening) return
        getSystemService(LocationManager::class.java).removeUpdates(listener as LocationListener)
        listening = false
    }

    private fun finish() {
        sessionId = null
        worker.removeCallbacks(heartbeat)
        stopListening()
        wakeLock.release()
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun toJson(location: Location): JSONObject {
        val age = SystemClock.elapsedRealtimeNanos() - location.elapsedRealtimeNanos
        return JSONObject()
            .put("mono_ms", location.elapsedRealtimeNanos / 1_000_000)
            // The phone's clock, to match the other times of the run.
            .put("wall_ms", System.currentTimeMillis() - age / 1_000_000)
            .put("latitude", location.latitude)
            .put("longitude", location.longitude)
            .put("accuracy_m", if (location.hasAccuracy()) location.accuracy.toDouble() else JSONObject.NULL)
            .put("altitude_m", if (location.hasAltitude()) location.altitude else JSONObject.NULL)
    }

    companion object {
        private const val TAG = "RecordingService"
        private const val CHANNEL = "recording"
        private const val NOTIFICATION_ID = 1
        private const val INTERRUPTED_ID = 2
        private const val INTERVAL_MS = 1_000L
        private const val HEARTBEAT_MS = 10_000L

        /** Longer than some heartbeats, so that it never ends between two of them. */
        private const val WAKE_MS = 60_000L
        private const val NOTIFY_MS = 10_000L
        private const val MAX_FAILURES = 3
        private const val EXTRA_SESSION = "session"
        private const val ACTION_START = "start"
        private const val ACTION_REFRESH = "refresh"
        private const val ACTION_PAUSE = "pause"
        private const val ACTION_RESUME = "resume"
        private const val ACTION_FINISH = "finish"

        fun start(context: Context, sessionId: String) {
            val intent = Intent(context, RecordingService::class.java)
                .setAction(ACTION_START)
                .putExtra(EXTRA_SESSION, sessionId)
            context.startForegroundService(intent)
        }

        fun refresh(context: Context) {
            context.startService(Intent(context, RecordingService::class.java).setAction(ACTION_REFRESH))
        }

        private fun createChannel(context: Context) {
            val name = context.getString(R.string.recording_channel)
            context.getSystemService(NotificationManager::class.java)
                .createNotificationChannel(NotificationChannel(CHANNEL, name, NotificationManager.IMPORTANCE_LOW))
        }

        /** Says that a run waits for a decision, but only when one does. Not on the main thread. */
        internal fun showInterrupted(context: Context) {
            val run = try {
                CoreBridge.current(context)
            } catch (_: CoreBridge.CoreException) {
                null
            }
            val notifications = context.getSystemService(NotificationManager::class.java)
            if (run?.getString("state") != "INTERRUPTED" || !notifications.areNotificationsEnabled()) return
            createChannel(context)
            notifications.notify(
                INTERRUPTED_ID,
                NotificationCompat.Builder(context, CHANNEL)
                    .setSmallIcon(R.drawable.ic_notification)
                    .setContentTitle(context.getString(R.string.recording_interrupted_title))
                    .setContentText(context.getString(R.string.recording_interrupted_text))
                    .setContentIntent(openApp(context))
                    .setAutoCancel(true)
                    .build(),
            )
        }

        internal fun notification(context: Context, run: JSONObject?, saving: Boolean = true): Notification {
            val paused = run?.getString("state") == "PAUSED"
            val title = context.getString(if (paused) R.string.recording_paused else R.string.recording_title)
            // For a locked screen, which others can read.
            val public = NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .setShowWhen(false)
                .build()
            val builder = NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .setContentText(text(context, run, paused, saving))
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(public)
                .setContentIntent(openApp(context))
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            if (paused) {
                builder.setShowWhen(false)
                    .addAction(0, context.getString(R.string.recording_resume), action(context, ACTION_RESUME))
                    // Not while running: one wrong touch must not end a run.
                    .addAction(0, context.getString(R.string.recording_finish), action(context, ACTION_FINISH))
            } else {
                if (run != null) {
                    builder.setUsesChronometer(true).setShowWhen(true)
                        .setWhen(System.currentTimeMillis() - run.getLong("activeMs"))
                }
                builder.addAction(0, context.getString(R.string.recording_pause), action(context, ACTION_PAUSE))
            }
            return builder.build()
        }

        private fun text(context: Context, run: JSONObject?, paused: Boolean, saving: Boolean): String {
            if (!saving) return context.getString(R.string.recording_not_saving)
            val distance = run?.takeIf { !it.isNull("distanceM") }
                ?.let { String.format(Locale.getDefault(), "%.2f", it.getDouble("distanceM") / 1000) }
            return when {
                paused -> {
                    val time = DateUtils.formatElapsedTime(run!!.getLong("activeMs") / 1000)
                    if (distance == null) time
                    else context.getString(R.string.recording_time_distance, time, distance)
                }
                distance == null -> context.getString(R.string.recording_waiting)
                !run.getBoolean("hasSignal") -> context.getString(R.string.recording_distance_waiting, distance)
                run.isNull("currentPaceSPerKm") -> context.getString(R.string.recording_distance, distance)
                else -> {
                    val pace = DateUtils.formatElapsedTime(run.getLong("currentPaceSPerKm")).trimStart('0')
                    context.getString(R.string.recording_distance_pace, distance, pace)
                }
            }
        }

        private fun action(context: Context, name: String): PendingIntent = PendingIntent.getService(
            context,
            0,
            Intent(context, RecordingService::class.java).setAction(name),
            PendingIntent.FLAG_IMMUTABLE,
        )
    }
}
