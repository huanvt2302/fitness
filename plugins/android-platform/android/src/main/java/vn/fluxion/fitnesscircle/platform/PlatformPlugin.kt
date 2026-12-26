package vn.fluxion.fitnesscircle.platform

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.app.ForegroundServiceStartNotAllowedException
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.location.LocationManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.RemoteException
import android.provider.Settings
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.result.ActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.credentials.CredentialManager
import androidx.health.connect.client.PermissionController
import androidx.lifecycle.Lifecycle
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import app.tauri.plugin.PluginManager
import java.io.File
import java.io.IOException
import java.security.GeneralSecurityException
import java.util.concurrent.CancellationException
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import org.json.JSONArray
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
    private val pictures = Pictures(context)
    private val google by lazy { GoogleSignIn(CredentialManager.create(context)) }
    private val transfer = Transfer(context)
    private val openDialog = AtomicReference<Dialog?>()
    private var signIn: Job? = null

    /** A guided workout is in front, and the person wants to see it all the time. */
    private var staysOn = false
    private val bars = SystemBars()

    /** The screen that was shown last. The one this plugin started with may have been replaced. */
    private var screen = activity as? ComponentActivity

    init {
        Crashes.watch(context)
        // Left behind if Android ended the app while the camera was open.
        pictures.deleteOriginals()
    }

    // Theme

    /** Null for a dark theme means the one of the phone. */
    @Command
    fun themeShow(invoke: Invoke) {
        val args = invoke.getArgs()
        val dark = if (args.isNull("dark")) null else args.getBoolean("dark")
        activity.runOnUiThread {
            bars.choose(dark)
            screen?.let(bars::apply)
            invoke.resolve()
        }
    }

    @Command
    fun screenKeepOn(invoke: Invoke) {
        val on = invoke.getArgs().getBoolean("on")
        activity.runOnUiThread {
            staysOn = on
            screen?.let(::applyStaysOn)
            invoke.resolve()
        }
    }

    /** Belongs to the window, so Android forgets it together with the window. */
    private fun applyStaysOn(activity: ComponentActivity) {
        val flag = WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
        if (staysOn) activity.window.addFlags(flag) else activity.window.clearFlags(flag)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        screen?.let(bars::apply)
    }

    override fun onDestroy(activity: AppCompatActivity) {
        if (screen === activity) screen = null
    }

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

    @Command
    fun healthSteps(invoke: Invoke) = answer(invoke) { health.steps(invoke.getArgs().getLong("days")) }

    /** Opens the first page that this phone has. */
    @Command
    fun healthOpen(invoke: Invoke) {
        for (page in health.pages()) {
            try {
                activity.startActivity(page)
                return invoke.resolve()
            } catch (_: ActivityNotFoundException) {
                continue
            } catch (_: SecurityException) {
                continue
            }
        }
        invoke.reject("page", "UNAVAILABLE")
    }

    // Runtime permissions

    @Command
    fun locationPermission(invoke: Invoke) =
        permission(invoke, Manifest.permission.ACCESS_FINE_LOCATION, "location", "locationResult")

    @PermissionCallback
    fun locationResult(invoke: Invoke) {
        val name = Manifest.permission.ACCESS_FINE_LOCATION
        val approximate = !isGranted(name) && isGranted(Manifest.permission.ACCESS_COARSE_LOCATION)
        if (approximate) resolve(invoke, value("APPROXIMATE")) else permissionResult(invoke, name)
    }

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
    fun recordingCheck(invoke: Invoke) = answer(invoke) {
        val hasGps = hasGps()
        val location = context.getSystemService(LocationManager::class.java)
        val newer = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P
        JSONObject()
            .put("hasGps", hasGps)
            .put("precise", isGranted(Manifest.permission.ACCESS_FINE_LOCATION))
            .put("approximate", isGranted(Manifest.permission.ACCESS_COARSE_LOCATION))
            .put("locationOn", hasGps && location.isProviderEnabled(LocationManager.GPS_PROVIDER))
            .put("notificationsOn", NotificationManagerCompat.from(context).areNotificationsEnabled())
            .put(
                "locationPowerSaveMode",
                if (newer) context.getSystemService(PowerManager::class.java).locationPowerSaveMode else 0,
            )
            .put("backgroundRestricted", isRestricted())
            .put("manufacturer", Build.MANUFACTURER.orEmpty())
    }

    private fun hasGps(): Boolean {
        val providers = context.getSystemService(LocationManager::class.java)?.allProviders.orEmpty()
        return LocationManager.GPS_PROVIDER in providers
    }

    private fun isRestricted() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P &&
        context.getSystemService(ActivityManager::class.java).isBackgroundRestricted

    @Command
    fun recordingStart(invoke: Invoke) {
        if (!isGranted(Manifest.permission.ACCESS_FINE_LOCATION)) {
            return invoke.reject("permission", "PERMISSION_DENIED")
        }
        // Asking a missing receiver for positions would end the app.
        if (!hasGps()) return invoke.reject("gps", "UNAVAILABLE")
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
        val args = invoke.getArgs()
        Alarms.replace(context, args.getJSONArray("alarms"), args.getBoolean("refreshDaily"))
        null
    }

    @Command
    fun reminderState(invoke: Invoke) = answer(invoke) {
        JSONObject().put("allowed", Alarms.areAllowed(context)).put("backgroundRestricted", isRestricted())
    }

    @Command
    fun phonePageOpen(invoke: Invoke) = answer(invoke) {
        val intent = when (invoke.getArgs().getString("page")) {
            "NOTIFICATIONS" -> Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
            "LOCATION" -> Intent(Settings.ACTION_LOCATION_SOURCE_SETTINGS)
            // The address is part of the app. Without a browser, nothing else could show it.
            "POLICY" -> {
                val address = Uri.parse(invoke.getArgs().getString("url"))
                context.startActivity(
                    Intent(Intent.ACTION_VIEW, address).addCategory(Intent.CATEGORY_BROWSABLE)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
                return@answer null
            }
            else -> Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null),
            )
        }
        try {
            context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: ActivityNotFoundException) {
            context.startActivity(Intent(Settings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
        null
    }

    @Command
    fun bootCount(invoke: Invoke) = answer(invoke) {
        JSONObject().put("count", Settings.Global.getInt(context.contentResolver, Settings.Global.BOOT_COUNT, -1))
    }

    @Command
    fun restShow(invoke: Invoke) = answer(invoke) {
        RestTimer.show(context, invoke.getArgs().getInt("seconds"))
        null
    }

    @Command
    fun restHide(invoke: Invoke) = answer(invoke) {
        RestTimer.hide(context)
        null
    }

    // Widget

    @Command
    fun widgetState(invoke: Invoke) = answer(invoke) {
        JSONObject().put("canAdd", FitnessWidget.canAdd(context)).put("placed", FitnessWidget.placed(context))
    }

    /** Android asks the person. */
    @Command
    fun widgetAdd(invoke: Invoke) {
        if (FitnessWidget.add(context)) invoke.resolve() else invoke.reject("widget", "UNAVAILABLE")
    }

    /** Answers at once, because the reading calls back into Rust. */
    @Command
    fun widgetRefresh(invoke: Invoke) {
        FitnessWidget.refresh(context)
        invoke.resolve()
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

    // Pictures

    @Command
    fun photoPick(invoke: Invoke) = openDialog(invoke, "photoPickResult") {
        PickVisualMedia().createIntent(activity, PickVisualMediaRequest(PickVisualMedia.ImageOnly))
    }

    @Command
    fun photoCapture(invoke: Invoke) = openDialog(invoke, "photoCaptureResult") { pictures.cameraIntent() }

    @ActivityCallback
    fun photoPickResult(invoke: Invoke, result: ActivityResult) = pictureResult(invoke) {
        PickVisualMedia().parseResult(result.resultCode, result.data)?.let { pictures.prepare(it) }
    }

    @ActivityCallback
    fun photoCaptureResult(invoke: Invoke, result: ActivityResult) = pictureResult(invoke) {
        pictures.takeOriginal(accepted = result.resultCode == Activity.RESULT_OK)
    }

    @Command
    fun photosClear(invoke: Invoke) = answer(invoke) {
        pictures.clear()
        null
    }

    // One of Android's screens at a time, for pictures and files

    private class Dialog(val invoke: Invoke) {
        /** The picker, camera or place for a file has answered, and the answer is being worked on. */
        var answered = false
    }

    /** A second tap is refused, because Android would open a second picker over the first. */
    private fun openDialog(invoke: Invoke, callback: String, intent: () -> Intent) {
        val dialog = Dialog(invoke)
        if (!openDialog.compareAndSet(null, dialog)) return invoke.reject("BUSY", "BUSY")
        try {
            startActivityForResult(invoke, intent(), callback)
        } catch (e: Exception) {
            openDialog.set(null)
            reject(invoke, e)
        }
    }

    private fun pictureResult(invoke: Invoke, work: suspend () -> Pictures.Photo?) =
        dialogResult(invoke) { work()?.let(::photo) }

    /** The next dialog can open when `work` is done. */
    private fun dialogResult(invoke: Invoke, work: suspend () -> Any?) {
        val dialog = openDialog.get()?.takeIf { it.invoke === invoke } ?: return
        dialog.answered = true
        answer(invoke) {
            try {
                value(work())
            } finally {
                openDialog.compareAndSet(dialog, null)
            }
        }
    }

    private fun photo(photo: Pictures.Photo) = JSONObject()
        .put("path", photo.file.path)
        .put("width", photo.width)
        .put("height", photo.height)

    override fun onResume(activity: AppCompatActivity) {
        screen = activity
        bars.apply(activity)
        applyStaysOn(activity)
        checkOpenDialog(activity)
    }

    /**
     * Android gives no answer when the activity that opened the picker was closed for good. Without this check
     * no other one could be opened. An activity that is recreated under an open picker is "resumed" for a
     * moment too, so the state is read again a little later.
     */
    private fun checkOpenDialog(activity: AppCompatActivity) {
        val dialog = openDialog.get() ?: return
        Handler(Looper.getMainLooper()).postDelayed({
            val visible = activity.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
            if (visible && !dialog.answered && openDialog.compareAndSet(dialog, null)) {
                pictures.deleteOriginals()
                resolve(dialog.invoke, value(null))
            }
        }, ANSWER_WAIT_MS)
    }

    // The person's own file

    /** `false` when the person closes the dialog. */
    @Command
    fun transferSave(invoke: Invoke) = openDialog(invoke, "transferSaveResult") {
        transfer.saveIntent(invoke.getArgs().getString("name"))
    }

    @ActivityCallback
    fun transferSaveResult(invoke: Invoke, result: ActivityResult) = dialogResult(invoke) {
        val target = chosen(result)
        if (target != null) transfer.save(File(invoke.getArgs().getString("folder")), target)
        target != null
    }

    /** Null when the person closes the dialog. */
    @Command
    fun transferOpen(invoke: Invoke) = openDialog(invoke, "transferOpenResult") { transfer.openIntent() }

    @ActivityCallback
    fun transferOpenResult(invoke: Invoke, result: ActivityResult) = dialogResult(invoke) {
        val args = invoke.getArgs()
        val skip = args.getJSONArray("skip")
        val limits = Transfer.Limits(
            (0 until skip.length()).map(skip::getString),
            args.getInt("maxEntries"),
            args.getLong("maxEntryBytes"),
            args.getLong("maxTotalBytes"),
        )
        chosen(result)?.let { source ->
            JSONArray(
                transfer.open(source, File(args.getString("folder")), limits)
                    .map { JSONObject().put("name", it.name).put("path", it.file.path).put("bytes", it.bytes) },
            )
        }
    }

    private fun chosen(result: ActivityResult): Uri? =
        result.data?.data.takeIf { result.resultCode == Activity.RESULT_OK }

    @Command
    fun lastExit(invoke: Invoke) = answer(invoke) { value(Crashes.lastExit(context)) }

    // Google

    /** The newest request counts: the earlier one, whose sheet cannot be open any more, answers null. */
    @Command
    fun googleIdToken(invoke: Invoke) {
        val args = invoke.getArgs()
        val clientId = args.getString("serverClientId")
        val nonce = args.getString("hashedNonce")
        signIn?.cancel()
        signIn = answer(invoke) {
            try {
                // The activity this plugin started with may have been replaced.
                value(google.idToken(PluginManager.activity ?: activity, clientId, nonce))
            } catch (_: CancellationException) {
                value(null)
            }
        }
    }

    @Command
    fun googleClearState(invoke: Invoke) = answer(invoke) {
        google.clear()
        null
    }

    private fun value(value: Any?) = JSONObject().put("value", value ?: JSONObject.NULL)

    private fun resolve(invoke: Invoke, data: JSONObject?) =
        if (data == null) invoke.resolve() else invoke.resolve(JSObject(data.toString()))

    /** Runs off the main thread. */
    private fun answer(invoke: Invoke, work: suspend () -> JSONObject?) = scope.launch {
        try {
            resolve(invoke, work())
        } catch (e: Exception) {
            reject(invoke, e)
        }
    }

    /** Replies with an error name only, because messages could hold personal data. */
    private fun reject(invoke: Invoke, error: Exception) {
        val name = when (error) {
            is CodedException -> error.code
            is SecurityException -> "PERMISSION_DENIED"
            is ActivityNotFoundException -> "UNAVAILABLE"
            is RemoteException, is IOException -> "IO"
            is GeneralSecurityException -> "KEYSTORE"
            else -> error.javaClass.simpleName
        }
        invoke.reject(name, name)
    }

    private companion object {
        const val ANSWER_WAIT_MS = 1_000L
    }
}
