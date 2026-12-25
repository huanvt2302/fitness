package vn.fluxion.fitnesscircle.platform

import android.Manifest
import android.app.Activity
import android.app.ForegroundServiceStartNotAllowedException
import android.content.pm.PackageManager
import android.os.Build
import android.os.RemoteException
import androidx.activity.result.ActivityResult
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.health.connect.client.PermissionController
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.IOException
import java.security.GeneralSecurityException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import org.json.JSONObject

@TauriPlugin(
    permissions = [
        Permission(
            strings = [Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION],
            alias = "location",
        ),
        Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications"),
    ],
)
class PlatformPlugin(private val activity: Activity) : Plugin(activity) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val context = activity.applicationContext
    private val health = HealthReader(context)
    private val secrets = SecretStore(context)

    // Health Connect

    @Command
    fun healthState(invoke: Invoke) = answer(invoke) { health.state() }

    @Command
    fun healthRequestPermissions(invoke: Invoke) {
        if (health.availability() != "AVAILABLE") return invoke.reject("unavailable", "UNAVAILABLE")
        val types = invoke.getArgs().getJSONArray("types")
        val wanted = (0 until types.length()).mapNotNull { HealthReader.TYPES[types.getString(it)] }.toSet()
        val intent = PermissionController.createRequestPermissionResultContract().createIntent(activity, wanted)
        startActivityForResult(invoke, intent, "healthPermissionResult")
    }

    /** The result can be missing after the activity is recreated, so the real state is read again. */
    @ActivityCallback
    @Suppress("UNUSED_PARAMETER")
    fun healthPermissionResult(invoke: Invoke, result: ActivityResult) = healthState(invoke)

    @Command
    fun healthNewToken(invoke: Invoke) = answer(invoke) { value(health.newToken()) }

    @Command
    fun healthRange(invoke: Invoke) = answer(invoke) {
        val args = invoke.getArgs()
        health.range(args.getLong("fromMs"), args.getLong("toMs"), args.stringOrNull("page"))
    }

    @Command
    fun healthChanges(invoke: Invoke) = answer(invoke) { health.changes(invoke.getArgs().getString("token")) }

    // Runtime permissions

    @Command
    fun locationPermission(invoke: Invoke) =
        permission(invoke, Manifest.permission.ACCESS_FINE_LOCATION, "location", "locationResult")

    @PermissionCallback
    fun locationResult(invoke: Invoke) = permissionResult(invoke, Manifest.permission.ACCESS_FINE_LOCATION)

    @Command
    fun notificationPermission(invoke: Invoke) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return resolve(invoke, value("GRANTED"))
        permission(invoke, Manifest.permission.POST_NOTIFICATIONS, "notifications", "notificationResult")
    }

    @PermissionCallback
    fun notificationResult(invoke: Invoke) = permissionResult(invoke, Manifest.permission.POST_NOTIFICATIONS)

    private fun permission(invoke: Invoke, name: String, alias: String, callback: String) {
        if (isGranted(name)) resolve(invoke, value("GRANTED")) else requestPermissionForAlias(alias, invoke, callback)
    }

    private fun permissionResult(invoke: Invoke, name: String) = resolve(
        invoke,
        value(
            when {
                isGranted(name) -> "GRANTED"
                ActivityCompat.shouldShowRequestPermissionRationale(activity, name) -> "DENIED"
                else -> "BLOCKED"
            },
        ),
    )

    private fun isGranted(name: String) =
        ContextCompat.checkSelfPermission(context, name) == PackageManager.PERMISSION_GRANTED

    // Recording

    @Command
    fun recordingStart(invoke: Invoke) {
        if (!isGranted(Manifest.permission.ACCESS_FINE_LOCATION)) {
            return invoke.reject("permission", "PERMISSION_DENIED")
        }
        try {
            RecordingService.start(context, invoke.getArgs().getString("sessionId"))
            invoke.resolve()
        } catch (e: IllegalStateException) {
            // Android 12 and later refuse a start from the background.
            val blocked = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && e is ForegroundServiceStartNotAllowedException
            invoke.reject("service", if (blocked) "PERMISSION_DENIED" else "SERVICE")
        }
    }

    @Command
    fun recordingRefresh(invoke: Invoke) {
        RecordingService.refresh(context)
        invoke.resolve()
    }

    // Reminders

    @Command
    fun alarmsReplace(invoke: Invoke) = answer(invoke) {
        Alarms.replace(context, invoke.getArgs().getJSONArray("alarms"))
        null
    }

    // Secrets

    @Command
    fun secretStore(invoke: Invoke) = answer(invoke) {
        secrets.store(invoke.getArgs().getString("name"), invoke.getArgs().getString("value"))
        null
    }

    @Command
    fun secretLoad(invoke: Invoke) = answer(invoke) { value(secrets.load(invoke.getArgs().getString("name"))) }

    @Command
    fun secretDelete(invoke: Invoke) = answer(invoke) {
        secrets.delete(invoke.getArgs().getString("name"))
        null
    }

    private fun value(value: String?) = JSONObject().put("value", value ?: JSONObject.NULL)

    private fun resolve(invoke: Invoke, data: JSONObject?) =
        if (data == null) invoke.resolve() else invoke.resolve(JSObject(data.toString()))

    /** Runs off the main thread. Replies with an error name only, because messages could hold personal data. */
    private fun answer(invoke: Invoke, work: suspend () -> JSONObject?) {
        scope.launch {
            try {
                resolve(invoke, work())
            } catch (_: SecurityException) {
                invoke.reject("permission", "PERMISSION_DENIED")
            } catch (e: Exception) {
                val name = when (e) {
                    is RemoteException, is IOException -> "IO"
                    is GeneralSecurityException -> "KEYSTORE"
                    else -> e.javaClass.simpleName
                }
                invoke.reject(name, name)
            }
        }
    }
}
