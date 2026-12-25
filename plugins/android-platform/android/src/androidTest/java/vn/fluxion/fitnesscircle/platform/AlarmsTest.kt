package vn.fluxion.fitnesscircle.platform

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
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
        return Alarms.replace(context, list, at)
    }

    @After
    fun clear() {
        replace(now)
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
