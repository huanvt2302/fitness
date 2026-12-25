package vn.fluxion.fitnesscircle.platform

import android.content.Context
import org.json.JSONObject

/** Calls the Rust core directly. Works when no activity or WebView exists. */
internal object CoreBridge {
    init {
        System.loadLibrary("fitness_app_lib")
    }

    class CoreException(val code: String) : Exception(code)

    /** Saves GPS samples and returns the run. An empty array only reports that recording is alive. */
    fun append(context: Context, sessionId: String, samplesJson: String): JSONObject =
        unwrap(recorderAppend(context.dataDir.path, sessionId, samplesJson))

    fun command(context: Context, sessionId: String, command: String): JSONObject =
        unwrap(recorderCommand(context.dataDir.path, sessionId, command))

    /** The unfinished run, or null. */
    fun current(context: Context): JSONObject? =
        unwrap(recorderCurrent(context.dataDir.path)).optJSONObject("run")

    /** The complete list of alarms for this time zone. */
    fun reminders(context: Context, zone: String): JSONObject =
        unwrap(remindersRebuild(context.dataDir.path, zone))

    /** What a due reminder says, or null when it should not be shown any more. */
    fun reminder(context: Context, zone: String, id: Long): JSONObject? =
        unwrap(reminderShow(context.dataDir.path, zone, id.toString())).optJSONObject("reminder")

    /** `SNOOZE`, `SKIP` or `DONE`. Returns the new list of alarms. */
    fun answer(context: Context, zone: String, id: Long, answer: String): JSONObject =
        unwrap(reminderAnswer(context.dataDir.path, zone, id.toString(), answer))

    /** What the widget may show, or null when that is nothing. */
    fun widget(context: Context, zone: String): JSONObject? =
        unwrap(widgetRead(context.dataDir.path, zone)).optJSONObject("widget")

    private fun unwrap(text: String): JSONObject {
        val reply = JSONObject(text)
        reply.optJSONObject("error")?.let { throw CoreException(it.getString("code")) }
        return reply.getJSONObject("ok")
    }

    @JvmStatic private external fun recorderAppend(dir: String, sessionId: String, samples: String): String
    @JvmStatic private external fun recorderCommand(dir: String, sessionId: String, command: String): String
    @JvmStatic private external fun recorderCurrent(dir: String): String
    @JvmStatic private external fun remindersRebuild(dir: String, zone: String): String
    @JvmStatic private external fun reminderShow(dir: String, zone: String, alarmId: String): String
    @JvmStatic private external fun widgetRead(dir: String, zone: String): String
    @JvmStatic private external fun reminderAnswer(dir: String, zone: String, alarmId: String, answer: String): String
}
