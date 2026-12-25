package vn.fluxion.fitnesscircle.platform

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.changes.DeletionChange
import androidx.health.connect.client.changes.UpsertionChange
import androidx.health.connect.client.permission.HealthPermission
import androidx.health.connect.client.records.DistanceRecord
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.records.metadata.Device
import androidx.health.connect.client.request.AggregateGroupByPeriodRequest
import androidx.health.connect.client.request.AggregateRequest
import androidx.health.connect.client.request.ChangesTokenRequest
import androidx.health.connect.client.request.ReadRecordsRequest
import androidx.health.connect.client.time.TimeRangeFilter
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.Period
import java.time.ZoneId
import org.json.JSONArray
import org.json.JSONObject

/** Reads Health Connect. Which records count is decided in Rust. */
internal class HealthReader(private val context: Context) {
    private val client by lazy { HealthConnectClient.getOrCreate(context) }

    fun availability(): String = when (HealthConnectClient.getSdkStatus(context)) {
        HealthConnectClient.SDK_AVAILABLE -> "AVAILABLE"
        HealthConnectClient.SDK_UNAVAILABLE_PROVIDER_UPDATE_REQUIRED -> "UPDATE_REQUIRED"
        else -> "UNAVAILABLE"
    }

    suspend fun state(): JSONObject {
        val availability = availability()
        val granted = if (availability == "AVAILABLE") granted() else emptySet()
        return JSONObject().put("availability", availability).put("granted", names(granted))
    }

    suspend fun newToken(): String =
        client.getChangesToken(ChangesTokenRequest(setOf(ExerciseSessionRecord::class)))

    suspend fun range(fromMs: Long, toMs: Long, page: String?): JSONObject {
        val response = client.readRecords(
            ReadRecordsRequest(
                ExerciseSessionRecord::class,
                TimeRangeFilter.between(Instant.ofEpochMilli(fromMs), Instant.ofEpochMilli(toMs)),
                pageSize = 100,
                pageToken = page,
            ),
        )
        val granted = granted()
        return JSONObject()
            .put("granted", names(granted))
            .put("records", toJson(response.records, granted))
            .put("nextPage", next(response.pageToken) ?: JSONObject.NULL)
    }

    suspend fun changes(token: String): JSONObject {
        val response = try {
            client.getChanges(token)
        } catch (_: IllegalArgumentException) {
            // Not a token of this Health Connect. Reading everything again is right here too.
            return JSONObject().put("expired", true)
        }
        if (response.changesTokenExpired) return JSONObject().put("expired", true)
        val granted = granted()
        val upserted = response.changes.filterIsInstance<UpsertionChange>()
            .mapNotNull { it.record as? ExerciseSessionRecord }
        val deleted = response.changes.filterIsInstance<DeletionChange>().map { it.recordId }
        return JSONObject()
            .put("expired", false)
            .put("granted", names(granted))
            .put("upserted", toJson(upserted, granted))
            .put("deleted", JSONArray(deleted))
            .put("nextToken", response.nextChangesToken)
            .put("hasMore", response.hasMore)
    }

    /** The totals of Health Connect itself, which counts steps of several apps once. */
    suspend fun steps(days: Long): JSONObject {
        val granted = granted()
        val today = LocalDate.now()
        val from = today.minusDays(days - 1)
        val answer = JSONObject().put("granted", names(granted)).put("fromDate", "$from").put("toDate", "$today")
        if (TYPES.getValue("STEPS") !in granted) return answer.put("days", JSONArray())
        val totals = client.aggregateGroupByPeriod(
            AggregateGroupByPeriodRequest(
                setOf(StepsRecord.COUNT_TOTAL),
                TimeRangeFilter.between(from.atStartOfDay(), today.plusDays(1).atStartOfDay()),
                Period.ofDays(1),
            ),
        )
        val list = totals.mapNotNull { day ->
            // A day without a value is unknown, not zero.
            val steps = day.result[StepsRecord.COUNT_TOTAL] ?: return@mapNotNull null
            JSONObject().put("localDate", "${day.startTime.toLocalDate()}").put("steps", steps)
        }
        return answer.put("days", JSONArray(list))
    }

    /** Pages that can be tried one after the other: the permissions of this app, or the store. */
    fun pages(): List<Intent> = when (availability()) {
        "AVAILABLE" -> buildList {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                val action = "android.health.connect.action.MANAGE_HEALTH_PERMISSIONS"
                add(Intent(action).putExtra(Intent.EXTRA_PACKAGE_NAME, context.packageName))
            }
            add(Intent(HealthConnectClient.ACTION_HEALTH_CONNECT_SETTINGS))
        }
        "UPDATE_REQUIRED" -> {
            val page = "market://details?id=com.google.android.apps.healthdata&url=healthconnect%3A%2F%2Fonboarding"
            listOf(Intent(Intent.ACTION_VIEW, Uri.parse(page)).setPackage("com.android.vending"))
        }
        else -> emptyList()
    }

    private suspend fun granted(): Set<String> = client.permissionController.getGrantedPermissions()

    private fun names(granted: Set<String>) = JSONArray(TYPES.filterValues { it in granted }.keys)

    /** Older versions of Health Connect answer with an empty text after the last page. */
    private fun next(page: String?): String? = page?.ifEmpty { null }

    private suspend fun toJson(sessions: List<ExerciseSessionRecord>, granted: Set<String>) =
        JSONArray(sessions.map { toJson(it, granted) })

    private suspend fun toJson(session: ExerciseSessionRecord, granted: Set<String>): JSONObject {
        val valid = session.endTime > session.startTime
        val distance = if (valid && TYPES.getValue("DISTANCE") in granted) distance(session) else null
        val heartRate = if (valid && TYPES.getValue("HEART_RATE") in granted) heartRate(session) else null
        val offset = session.startZoneOffset ?: ZoneId.systemDefault().rules.getOffset(session.startTime)
        val device = session.metadata.device?.let { listOfNotNull(it.manufacturer, it.model).joinToString(" ") }
        return JSONObject()
            .put("externalId", session.metadata.id)
            .put("sourcePackage", session.metadata.dataOrigin.packageName)
            .put("sourceName", appName(session.metadata.dataOrigin.packageName) ?: JSONObject.NULL)
            .put("sourceDevice", device?.ifBlank { null } ?: JSONObject.NULL)
            .put("deviceKind", deviceKind(session.metadata.device?.type) ?: JSONObject.NULL)
            .put("activityType", activityType(session.exerciseType))
            .put("title", session.title?.trim()?.take(100)?.ifEmpty { null } ?: JSONObject.NULL)
            .put("startMs", session.startTime.toEpochMilli())
            .put("endMs", session.endTime.toEpochMilli())
            .put("utcOffsetMinutes", offset.totalSeconds / 60)
            .put("modifiedMs", session.metadata.lastModifiedTime.toEpochMilli())
            .put("distanceM", distance ?: JSONObject.NULL)
            .put("avgHeartRateBpm", heartRate ?: JSONObject.NULL)
    }

    /** Null when Android does not let this app see the other one. */
    private fun appName(name: String): String? = try {
        val packages = context.packageManager
        packages.getApplicationLabel(packages.getApplicationInfo(name, 0)).toString().trim().ifEmpty { null }
    } catch (_: PackageManager.NameNotFoundException) {
        null
    }

    private fun deviceKind(type: Int?): String? = when (type) {
        null, Device.TYPE_UNKNOWN -> null
        Device.TYPE_WATCH, Device.TYPE_FITNESS_BAND -> "WATCH"
        Device.TYPE_PHONE -> "PHONE"
        else -> "OTHER"
    }

    // Only the app that recorded the session may supply its metrics.

    /**
     * Health Connect's own distance total leaves out apps that are not in the user's priority list,
     * so the records are added here. They come from one app, so they are not counted twice.
     */
    private suspend fun distance(session: ExerciseSessionRecord): Double? {
        var total: Double? = null
        var page: String? = null
        do {
            val response = client.readRecords(
                ReadRecordsRequest(
                    DistanceRecord::class, during(session), setOf(session.metadata.dataOrigin), pageToken = page,
                ),
            )
            for (record in response.records) {
                val length = Duration.between(record.startTime, record.endTime).toMillis()
                val shared = Duration.between(
                    maxOf(record.startTime, session.startTime), minOf(record.endTime, session.endTime),
                ).toMillis()
                if (length > 0) total = (total ?: 0.0) + record.distance.inMeters * shared / length
            }
            page = next(response.pageToken)
        } while (page != null)
        return total
    }

    private suspend fun heartRate(session: ExerciseSessionRecord): Long? = client.aggregate(
        AggregateRequest(setOf(HeartRateRecord.BPM_AVG), during(session), setOf(session.metadata.dataOrigin)),
    )[HeartRateRecord.BPM_AVG]

    private fun during(session: ExerciseSessionRecord) =
        TimeRangeFilter.between(session.startTime, session.endTime)

    private fun activityType(type: Int): String = when (type) {
        ExerciseSessionRecord.EXERCISE_TYPE_RUNNING,
        ExerciseSessionRecord.EXERCISE_TYPE_RUNNING_TREADMILL -> "RUNNING"
        ExerciseSessionRecord.EXERCISE_TYPE_WALKING -> "WALKING"
        ExerciseSessionRecord.EXERCISE_TYPE_BIKING,
        ExerciseSessionRecord.EXERCISE_TYPE_BIKING_STATIONARY -> "CYCLING"
        ExerciseSessionRecord.EXERCISE_TYPE_SWIMMING_OPEN_WATER,
        ExerciseSessionRecord.EXERCISE_TYPE_SWIMMING_POOL -> "SWIMMING"
        ExerciseSessionRecord.EXERCISE_TYPE_STRENGTH_TRAINING,
        ExerciseSessionRecord.EXERCISE_TYPE_WEIGHTLIFTING -> "GYM"
        else -> "OTHER"
    }

    companion object {
        /** Only what is read. Other types are not asked for. */
        val TYPES: Map<String, String> = mapOf(
            "EXERCISE" to HealthPermission.getReadPermission(ExerciseSessionRecord::class),
            "DISTANCE" to HealthPermission.getReadPermission(DistanceRecord::class),
            "HEART_RATE" to HealthPermission.getReadPermission(HeartRateRecord::class),
            "STEPS" to HealthPermission.getReadPermission(StepsRecord::class),
        )
    }
}
