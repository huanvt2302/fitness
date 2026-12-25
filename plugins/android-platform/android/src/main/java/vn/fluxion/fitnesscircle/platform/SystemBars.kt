package vn.fluxion.fitnesscircle.platform

import android.content.res.Configuration
import android.graphics.Color
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

/**
 * Keeps the signs of Android's bars, such as the clock, readable on the theme of the app. Android chooses their color
 * once, from the theme of the phone. Use it on the main thread only.
 */
internal class SystemBars {
    private var chosen = false
    private var dark: Boolean? = null

    /** Null follows the phone. */
    fun choose(dark: Boolean?) {
        chosen = true
        this.dark = dark
    }

    /** Call after [choose], for every new screen and after the phone has changed its theme. */
    fun apply(activity: ComponentActivity) {
        if (!chosen) return
        val isDark = dark ?: activity.resources.configuration.isNight()
        activity.enableEdgeToEdge(
            SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { isDark },
            SystemBarStyle.auto(LIGHT_SCRIM, DARK_SCRIM) { isDark },
        )
    }

    private fun Configuration.isNight() =
        uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES

    /** The colors that `enableEdgeToEdge` uses itself behind the buttons of older phones. */
    private companion object {
        val LIGHT_SCRIM = Color.argb(0xe6, 0xFF, 0xFF, 0xFF)
        val DARK_SCRIM = Color.argb(0x80, 0x1b, 0x1b, 0x1b)
    }
}
