package vn.fluxion.fitnesscircle.platform

import android.app.Notification
import android.app.NotificationManager
import android.os.ParcelFileDescriptor
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AlarmsTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val now = System.currentTimeMillis()
    private val hour = 3_600_000L

    private fun replace(at: Long, vararg alarms: Pair<Long, Long>): List<Long> {
        val list = JSONArray()
        for ((id, time) in alarms) list.put(JSONObject().put("alarmId", id).put("fireAtMs", time))
        return Alarms.replace(context, list, refreshDaily = false, now = at)
    }

    private val notifications = context.getSystemService(NotificationManager::class.java)
    private val realWords = Alarms.words

    private fun shown(tag: String): Notification? {
        // Android shows it a moment later.
        repeat(30) {
            notifications.activeNotifications.find { it.tag == tag }?.let { return it.notification }
            Thread.sleep(100)
        }
        return null
    }

    private fun title(notification: Notification) = notification.extras.getString(Notification.EXTRA_TITLE)

    @Before
    fun prepare() {
        val command = "pm grant ${context.packageName} android.permission.POST_NOTIFICATIONS"
        ParcelFileDescriptor.AutoCloseInputStream(
            InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(command),
        ).use { it.readBytes() }
        Alarms.words = { _, _ -> JSONObject().put("title", "Invented plan").put("localTime", "18:00") }
    }

    @After
    fun clear() {
        Alarms.words = realWords
        RestTimer.hide(context)
        replace(now)
        notifications.cancelAll()
    }

    @Test
    fun aReminderHasButtonsAndHidesThePlanOnALockedScreen() {
        replace(now, 1L to now + hour)
        Alarms.deliver(context, 1)
        val reminder = checkNotNull(shown("reminder"))
        assertEquals("Invented plan · 18:00", reminder.extras.getString(Notification.EXTRA_TEXT))
        assertEquals(3, reminder.actions.size)
        assertEquals(Notification.VISIBILITY_PRIVATE, reminder.visibility)
        assertEquals(title(reminder), title(reminder.publicVersion))
        assertNull(reminder.publicVersion.extras.getString(Notification.EXTRA_TEXT))
    }

    @Test
    fun aSettledWorkoutIsSilentAndAnErrorGivesAPlainReminder() {
        replace(now, 1L to now + hour, 2L to now + hour)
        Alarms.words = { _, _ -> null }
        Alarms.deliver(context, 1)
        Thread.sleep(500)
        assertTrue(notifications.activeNotifications.none { it.tag == "reminder" })
        Alarms.words = { _, _ -> throw CoreBridge.CoreException("INTERNAL") }
        Alarms.deliver(context, 2)
        val reminder = checkNotNull(shown("reminder"))
        assertNull(reminder.extras.getString(Notification.EXTRA_TEXT))
        assertNull(reminder.actions)
    }

    @Test
    fun aRestCountsDownAndTellsItsEnd() {
        RestTimer.show(context, 60)
        assertTrue(checkNotNull(shown("rest")).extras.getBoolean(Notification.EXTRA_CHRONOMETER_COUNT_DOWN))
        // A new rest replaces it, and an alarm of the earlier one no longer counts.
        RestTimer.show(context, 2)
        RestTimer.over(context, 0)
        assertNotNull(shown("rest"))
        // Android lets no alarm ring in less than 5 seconds.
        Thread.sleep(8_000)
        assertEquals(context.getString(R.string.rest_over), title(checkNotNull(shown("rest"))))
        RestTimer.hide(context)
        Thread.sleep(500)
        assertTrue(notifications.activeNotifications.none { it.tag == "rest" })
    }

    @Test
    fun aMissedReminderIsShownOnce() {
        assertEquals(emptyList<Long>(), replace(now, 1L to now + hour, 2L to now + 3 * hour))
        val later = now + hour + 60_000
        assertEquals(listOf(1L), replace(later, 1L to now + hour, 2L to now + 3 * hour))
        assertEquals(emptyList<Long>(), replace(later, 1L to now + hour, 2L to now + 3 * hour))
    }

    @Test
    fun aDeliveredReminderIsNotRepeated() {
        replace(now, 1L to now + hour)
        Alarms.deliver(context, 1)
        assertEquals(emptyList<Long>(), replace(now + hour + 1, 1L to now + hour))
    }

    @Test
    fun aPlanMovedIntoThePastIsSilent() {
        replace(now, 1L to now + hour)
        assertEquals(emptyList<Long>(), replace(now, 1L to now - 60_000, 2L to now - 60_000))
    }

    @Test
    fun aRemovedReminderIsNotShown() {
        replace(now, 1L to now + hour)
        assertEquals(emptyList<Long>(), replace(now + 2 * hour))
    }
}
