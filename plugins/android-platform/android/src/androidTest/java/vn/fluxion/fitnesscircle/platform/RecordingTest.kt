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
            PlatformPlugin(host).recordingStart(Invoke(1, "test", 0, 1, send, args, ObjectMapper()))
        }
        val (callback, answer) = checkNotNull(answers.poll(10, TimeUnit.SECONDS)) { "no answer" }
        assertEquals(1L, callback)
        assertEquals("UNAVAILABLE", answer.getString("code"))
    }

    @Test
    fun aLockedPhoneShowsNoTimeOrDistance() {
        for (state in listOf("RECORDING", "PAUSED")) {
            val run = JSONObject().put("state", state).put("activeMs", 754_000).put("distanceM", 2340.0)
            val full = RecordingService.notification(context, run)
            assertTrue(texts(full).contains("12:34"))
            assertEquals(Notification.VISIBILITY_PRIVATE, full.visibility)
            val public = checkNotNull(full.publicVersion) { "no public version" }
            assertFalse(texts(public).contains(Regex("[0-9]")))
            assertTrue(texts(public).isNotBlank())
        }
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
