package vn.fluxion.fitnesscircle.platform

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean
import org.json.JSONObject

/** Notes when the app stopped unexpectedly, for the problem list of the core. Never holds a message. */
internal object Crashes {
    /** Read by `problems.rs` at the next start. */
    const val FILE = "problem-android.json"
    private const val OWN = "vn.fluxion.fitnesscircle"
    private const val LINES = 5
    private const val EXITS = 10
    private val installed = AtomicBoolean()

    /** Can be called again. Android's own handling, which ends the app, still runs afterwards. */
    fun watch(context: Context) {
        if (installed.compareAndSet(false, true)) install(context)
    }

    fun install(context: Context) {
        val app = context.applicationContext
        val earlier = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            try {
                File(app.dataDir, FILE).writeText(describe(app, error, System.currentTimeMillis()))
            } catch (_: Throwable) {
                // Nothing may keep the app from ending as usual.
            }
            earlier?.uncaughtException(thread, error)
        }
    }

    fun describe(context: Context, error: Throwable, atMs: Long): String {
        val cause = generateSequence(error) { it.cause }.take(LINES).last()
        val own = cause.stackTrace.filter { it.className.startsWith(OWN) }.take(LINES)
            .map { "${it.fileName}:${it.lineNumber}" }
        val version = context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()
        return JSONObject()
            .put("atMs", atMs)
            .put("appVersion", version)
            .put("source", "ANDROID")
            .put("place", (listOf(cause.javaClass.name) + own).joinToString(", "))
            .toString()
    }

    /** The newest end that was not planned, as far as Android remembers. */
    fun lastExit(context: Context): JSONObject? {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return null
        val exits = context.getSystemService(ActivityManager::class.java)
            .getHistoricalProcessExitReasons(null, 0, EXITS)
        for (exit in exits) {
            val reason = when (exit.reason) {
                ApplicationExitInfo.REASON_CRASH -> "CRASH"
                ApplicationExitInfo.REASON_CRASH_NATIVE -> "CRASH_NATIVE"
                ApplicationExitInfo.REASON_ANR -> "ANR"
                else -> continue
            }
            return JSONObject().put("atMs", exit.timestamp).put("reason", reason)
        }
        return null
    }
}
