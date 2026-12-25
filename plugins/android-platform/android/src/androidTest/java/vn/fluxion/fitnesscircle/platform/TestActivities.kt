package vn.fluxion.fitnesscircle.platform

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity
import app.tauri.plugin.PluginManager

/** Forwards its lifecycle to Tauri as the app's own activity does. */
class HostActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        PluginManager.onCreate(this)
        current = this
    }

    override fun onResume() {
        super.onResume()
        PluginManager.onResume(this)
    }

    override fun onDestroy() {
        PluginManager.onDestroy(this)
        super.onDestroy()
    }

    /** A phone without a GPS receiver can lack the whole location service. */
    override fun getApplicationContext(): Context {
        val real = super.getApplicationContext()
        if (!withoutGps) return real
        return object : ContextWrapper(real) {
            override fun getSystemService(name: String): Any? =
                if (name == Context.LOCATION_SERVICE) null else super.getSystemService(name)

            override fun startForegroundService(service: Intent) = error("must not start")
        }
    }

    /** Opens the stand-in instead of the system's picker or camera, so that the test decides the answer. */
    @Deprecated("Used by AndroidX")
    override fun startActivityForResult(intent: Intent, requestCode: Int, options: Bundle?) {
        opened += intent
        if (nothingInstalled) throw ActivityNotFoundException()
        @Suppress("DEPRECATION")
        super.startActivityForResult(Intent(this, FakePickerActivity::class.java), requestCode, options)
    }

    companion object {
        @Volatile var current: HostActivity? = null
        @Volatile var nothingInstalled = false
        @Volatile var withoutGps = false
        val opened = mutableListOf<Intent>()
    }
}

class FakePickerActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        current = this
    }

    override fun onDestroy() {
        if (current === this) current = null
        super.onDestroy()
    }

    companion object {
        @Volatile var current: FakePickerActivity? = null
    }
}
