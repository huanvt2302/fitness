package vn.fluxion.fitnesscircle.platform

import android.content.pm.PackageManager
import android.os.ParcelFileDescriptor
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.records.DistanceRecord
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.Record
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.records.metadata.Device
import androidx.health.connect.client.records.metadata.Metadata
import androidx.health.connect.client.time.TimeRangeFilter
import androidx.health.connect.client.units.Length
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.temporal.ChronoUnit
import kotlin.reflect.KClass
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** Needs Android 14 or later, where the shell can grant health permissions. Uses synthetic records only. */
@RunWith(AndroidJUnit4::class)
class HealthReaderTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val reader = HealthReader(context)
    private val offset = ZoneOffset.ofHours(7)
    private val start = Instant.now().minus(5, ChronoUnit.HOURS).truncatedTo(ChronoUnit.SECONDS)

    /** `-e keep true` leaves the records, so that the app can import them. */
    private val keep = InstrumentationRegistry.getArguments().getString("keep") == "true"

    private val available get() = reader.availability() == "AVAILABLE"

    @Before
    fun prepare() = runBlocking {
        assumeTrue(available)
        for (name in listOf("EXERCISE", "DISTANCE", "HEART_RATE", "STEPS")) for (kind in listOf("READ", "WRITE")) {
            val command = "pm grant ${context.packageName} android.permission.health.${kind}_$name"
            ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command))
                .use { it.readBytes() }
        }
        clean()
    }

    @After
    fun finish() = runBlocking { if (available && !keep) clean() }

    @Test
    fun readsASessionWithItsOwnMetrics() = runBlocking<Unit> {
        val token = reader.newToken()
        write(withMetrics = true)
        val records = reader.range(start.minusSeconds(60).toEpochMilli(), Instant.now().toEpochMilli(), null)
            .getJSONArray("records")
        assertEquals(1, records.length())
        val run = records.getJSONObject(0)
        assertEquals("RUNNING", run.getString("activityType"))
        assertEquals(start.toEpochMilli(), run.getLong("startMs"))
        assertEquals(420, run.getInt("utcOffsetMinutes"))
        assertEquals(5000.0, run.getDouble("distanceM"), 0.01)
        assertEquals(150, run.getInt("avgHeartRateBpm"))
        assertEquals(context.packageName, run.getString("sourcePackage"))
        assertEquals("WATCH", run.getString("deviceKind"))
        assertEquals("Test Watch", run.getString("sourceDevice"))
        assertTrue(run.getString("sourceName").isNotBlank())

        val added = reader.changes(token)
        assertEquals(1, added.getJSONArray("upserted").length())
        if (keep) return@runBlocking
        client().deleteRecords(ExerciseSessionRecord::class, listOf(run.getString("externalId")), emptyList())
        val removed = reader.changes(added.getString("nextToken")).getJSONArray("deleted")
        assertEquals(run.getString("externalId"), removed.getString(0))
    }

    @Test
    fun aMissingMetricIsNull() = runBlocking {
        assumeTrue(!keep)
        write(withMetrics = false)
        val run = reader.range(start.minusSeconds(60).toEpochMilli(), Instant.now().toEpochMilli(), null)
            .getJSONArray("records").getJSONObject(0)
        assertTrue(run.isNull("distanceM") && run.isNull("avgHeartRateBpm"))
        assertEquals(JSONObject.NULL, run.get("title"))
    }

    @Test
    fun aTokenOfSomethingElseIsExpired() = runBlocking {
        assertTrue(reader.changes("not-a-token").getBoolean("expired"))
    }

    /** Two entries of one day are one total. The other days stay unknown. */
    @Test
    fun stepsAreTotalsOfDays() = runBlocking {
        assumeTrue(!keep)
        val zone = ZoneId.systemDefault()
        val day = LocalDate.now().minusDays(2)
        val records = listOf(8 to 1200L, 15 to 300L).map { (hour, count) ->
            val from = day.atTime(hour, 0).atZone(zone)
            StepsRecord(
                from.toInstant(), from.offset, from.plusMinutes(20).toInstant(), from.offset, count,
                Metadata.manualEntry(),
            )
        }
        client().insertRecords(records)
        val answer = reader.steps(30)
        assertEquals("${LocalDate.now().minusDays(29)}", answer.getString("fromDate"))
        val days = answer.getJSONArray("days")
        val totals = (0 until days.length()).associate {
            days.getJSONObject(it).run { getString("localDate") to getInt("steps") }
        }
        assertTrue(totals.size < 30 && totals.values.all { it > 0 })
        // Health Connect leaves out apps that are not in the person's list of sources.
        assumeTrue("The test app is not a source of steps on this phone", "$day" in totals)
        assertEquals(1500, totals["$day"])
    }

    @Test
    fun thePageOfHealthConnectExists() {
        val pages = reader.pages()
        assertTrue(pages.any { it.resolveActivity(context.packageManager) != null })
    }

    @Test
    fun onlyTypesThatAreReadAreAskedFor() {
        val used = listOf("EXERCISE", "DISTANCE", "HEART_RATE", "STEPS").map { "android.permission.health.READ_$it" }.toSet()
        assertEquals(used, HealthReader.TYPES.values.toSet())
        val declared = context.packageManager.getPackageInfo(context.packageName, PackageManager.GET_PERMISSIONS)
            .requestedPermissions.orEmpty().filter { it.startsWith("android.permission.health.READ_") }.toSet()
        assertEquals(used, declared)
    }

    private fun client() = HealthConnectClient.getOrCreate(context)

    private suspend fun write(withMetrics: Boolean) {
        val end = start.plus(30, ChronoUnit.MINUTES)
        val records = mutableListOf<Record>(
            ExerciseSessionRecord(
                startTime = start, startZoneOffset = offset, endTime = end, endZoneOffset = offset,
                metadata = Metadata.activelyRecorded(Device(Device.TYPE_WATCH, "Test", "Watch")), exerciseType = ExerciseSessionRecord.EXERCISE_TYPE_RUNNING,
            ),
        )
        if (withMetrics) {
            records += DistanceRecord(start, offset, end, offset, Length.meters(5000.0), Metadata.manualEntry())
            val samples = (0L until 30).map { HeartRateRecord.Sample(start.plus(it, ChronoUnit.MINUTES), 150) }
            records += HeartRateRecord(start, offset, end, offset, samples, Metadata.manualEntry())
        }
        client().insertRecords(records)
    }

    private suspend fun clean() {
        val all = TimeRangeFilter.between(Instant.now().minus(29, ChronoUnit.DAYS), Instant.now())
        val types: List<KClass<out Record>> =
            listOf(
                ExerciseSessionRecord::class, DistanceRecord::class, HeartRateRecord::class, StepsRecord::class,
            )
        for (type in types) client().deleteRecords(type, all)
    }
}
