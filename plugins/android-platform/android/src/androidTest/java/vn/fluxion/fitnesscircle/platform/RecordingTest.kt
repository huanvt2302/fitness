package vn.fluxion.fitnesscircle.platform

import android.app.Notification
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.ParcelFileDescriptor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.tauri.plugin.Invoke
import com.fasterxml.jackson.databind.ObjectMapper
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** The service itself needs the app's Rust library, which these tests do not have. */
@RunWith(AndroidJUnit4::class)
class RecordingTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context: Context = instrumentation.targetContext

    @After
    fun close() {
        HostActivity.withoutGps = false
        instrumentation.runOnMainSync { HostActivity.current?.finish() }
        HostActivity.current = null
    }

    @Test
    fun withoutGpsNoRecordingStarts() {
        val permission = "android.permission.ACCESS_FINE_LOCATION"
        val command = "pm grant ${context.packageName} $permission"
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command))
            .use { it.readBytes() }
        assertEquals(PackageManager.PERMISSION_GRANTED, context.checkSelfPermission(permission))

        HostActivity.withoutGps = true
        val (callback, answer) = ask { plugin, invoke -> plugin.recordingStart(invoke) }
        assertEquals(1L, callback)
        assertEquals("UNAVAILABLE", answer.getString("code"))
    }

    private fun run(state: String) = JSONObject().put("state", state).put("activeMs", 754_000)
        .put("distanceM", 2340.0).put("hasSignal", true).put("currentPaceSPerKm", 310)

    @Test
    fun aLockedPhoneShowsNoTimeOrDistance() {
        for (state in listOf("RECORDING", "PAUSED")) {
            val full = RecordingService.notification(context, run(state))
            assertTrue(texts(full).contains(Regex("2[.,]34")))
            assertEquals(Notification.VISIBILITY_PRIVATE, full.visibility)
            val public = checkNotNull(full.publicVersion) { "no public version" }
            assertFalse(texts(public).contains(Regex("[0-9]")))
            assertTrue(texts(public).isNotBlank())
            assertEquals(0, public.actions.orEmpty().size)
            for (extra in listOf(Notification.EXTRA_SHOW_CHRONOMETER, Notification.EXTRA_SHOW_WHEN)) {
                assertFalse(extra, public.extras.getBoolean(extra))
            }
        }
    }

    @Test
    fun theNotificationFollowsTheRun() {
        val running = RecordingService.notification(context, run("RECORDING"))
        assertTrue(running.extras.getBoolean(Notification.EXTRA_SHOW_CHRONOMETER))
        assertTrue(kotlin.math.abs(System.currentTimeMillis() - 754_000 - running.`when`) < 2_000)
        assertTrue(texts(running), texts(running).contains("5:10 /km"))
        // One wrong touch must not end a run.
        assertEquals(listOf(R.string.recording_pause), actions(running))

        val paused = RecordingService.notification(context, run("PAUSED"))
        assertFalse(paused.extras.getBoolean(Notification.EXTRA_SHOW_CHRONOMETER))
        assertTrue(texts(paused).contains("12:34"))
        assertEquals(listOf(R.string.recording_resume, R.string.recording_finish), actions(paused))

        val waiting = context.getString(R.string.recording_waiting)
        assertTrue(texts(RecordingService.notification(context, null)).endsWith(waiting))
        val quiet = RecordingService.notification(context, run("RECORDING").put("hasSignal", false))
        assertTrue(texts(quiet).contains(waiting) && texts(quiet).contains(Regex("2[.,]34")))
        val full = RecordingService.notification(context, run("RECORDING"), saving = false)
        assertTrue(texts(full).endsWith(context.getString(R.string.recording_not_saving)))
    }

    private fun actions(notification: Notification): List<Int> = notification.actions.map { action ->
        listOf(R.string.recording_pause, R.string.recording_resume, R.string.recording_finish)
            .single { context.getString(it) == action.title }
    }

    @Test
    fun theCheckReportsEveryFact() {
        val (_, facts) = ask { plugin, invoke -> plugin.recordingCheck(invoke) }
        val names = setOf(
            "hasGps", "precise", "approximate", "locationOn", "notificationsOn", "locationPowerSaveMode",
            "backgroundRestricted", "manufacturer",
        )
        assertEquals(names, facts.keys().asSequence().toSet())
    }

    private fun ask(call: (PlatformPlugin, Invoke) -> Unit): Pair<Long, JSONObject> {
        HostActivity.current = null
        context.startActivity(Intent(context, HostActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        val answers = LinkedBlockingQueue<Pair<Long, JSONObject>>()
        val send = { id: Long, data: String ->
            answers.add(id to JSONObject(data))
            Unit
        }
        val args = """{"sessionId":"00000000-0000-0000-0000-000000000001"}"""
        val host = waitForHost()
        instrumentation.runOnMainSync {
            call(PlatformPlugin(host), Invoke(1, "test", 0, 1, send, args, ObjectMapper()))
        }
        return checkNotNull(answers.poll(10, TimeUnit.SECONDS)) { "no answer" }
    }

    private fun texts(notification: Notification): String =
        listOf(Notification.EXTRA_TITLE, Notification.EXTRA_TEXT)
            .mapNotNull { notification.extras.getCharSequence(it) }
            .joinToString(" ")

    private fun waitForHost(): HostActivity {
        repeat(100) {
            HostActivity.current?.let { return it }
            Thread.sleep(100)
        }
        error("timed out")
    }
}
