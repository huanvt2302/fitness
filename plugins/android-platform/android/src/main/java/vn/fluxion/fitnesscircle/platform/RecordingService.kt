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
        thread = HandlerThread("recording").apply { start() }
        worker = Handler(thread.looper)
        notifications = getSystemService(NotificationManager::class.java)
        notifications.createNotificationChannel(
            NotificationChannel(CHANNEL, getString(R.string.recording_channel), NotificationManager.IMPORTANCE_LOW),
        )
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent == null) {
            // Android recreated the service. Location is not allowed again until the user opens the app.
            worker.post { showInterrupted() }
            stopSelf()
            return START_NOT_STICKY
        }
        when (intent.action) {
            ACTION_START -> {
                val type = ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
                ServiceCompat.startForeground(this, NOTIFICATION_ID, notification(this, null), type)
                notifications.cancel(INTERRUPTED_ID)
                val id = intent.getStringExtra(EXTRA_SESSION)
                worker.post {
                    sessionId = id
                    worker.removeCallbacks(heartbeat)
                    heartbeat.run()
                }
            }
            ACTION_REFRESH -> worker.post { append(emptyList()) }
            ACTION_PAUSE -> worker.post { command("PAUSE") }
            ACTION_RESUME -> worker.post { command("RESUME") }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        worker.post { stopListening() }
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
            follow(call(id))
        } catch (e: CoreBridge.CoreException) {
            Log.w(TAG, "core refused: ${e.message}")
            // The run was finished or discarded in the app. Other errors are tried again with the next sample.
            if (e.message == "NOT_FOUND") finish()
        }
    }

    private fun follow(run: JSONObject) {
        when (run.getString("state")) {
            "RECORDING" -> listen()
            "PAUSED" -> stopListening()
            else -> return finish()
        }
        notifications.notify(NOTIFICATION_ID, notification(this, run))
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
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun showInterrupted() {
        val open = try {
            CoreBridge.current(this) != null
        } catch (_: CoreBridge.CoreException) {
            false
        }
        if (!open || !notifications.areNotificationsEnabled()) return
        notifications.notify(
            INTERRUPTED_ID,
            NotificationCompat.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(getString(R.string.recording_interrupted_title))
                .setContentText(getString(R.string.recording_interrupted_text))
                .setContentIntent(openApp(this))
                .setAutoCancel(true)
                .build(),
        )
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
        private const val EXTRA_SESSION = "session"
        private const val ACTION_START = "start"
        private const val ACTION_REFRESH = "refresh"
        private const val ACTION_PAUSE = "pause"
        private const val ACTION_RESUME = "resume"

        fun start(context: Context, sessionId: String) {
            val intent = Intent(context, RecordingService::class.java)
                .setAction(ACTION_START)
                .putExtra(EXTRA_SESSION, sessionId)
            context.startForegroundService(intent)
        }

        fun refresh(context: Context) {
            context.startService(Intent(context, RecordingService::class.java).setAction(ACTION_REFRESH))
        }

        internal fun notification(context: Context, run: JSONObject?): Notification {
            val paused = run?.getString("state") == "PAUSED"
            val action = if (paused) ACTION_RESUME else ACTION_PAUSE
            val text = when {
                run == null || run.isNull("distanceM") -> context.getString(R.string.recording_waiting)
                else -> context.getString(
                    R.string.recording_progress,
                    DateUtils.formatElapsedTime(run.getLong("activeMs") / 1000),
                    String.format(Locale.getDefault(), "%.2f", run.getDouble("distanceM") / 1000),
                )
            }
            val title = context.getString(if (paused) R.string.recording_paused else R.string.recording_title)
            // For a locked screen, which others can read.
            val public = NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .build()
            return NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .setContentText(text)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(public)
                .setContentIntent(openApp(context))
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
                .addAction(
                    0,
                    context.getString(if (paused) R.string.recording_resume else R.string.recording_pause),
                    PendingIntent.getService(
                        context,
                        0,
                        Intent(context, RecordingService::class.java).setAction(action),
                        PendingIntent.FLAG_IMMUTABLE,
                    ),
                )
                .build()
        }
    }
}
