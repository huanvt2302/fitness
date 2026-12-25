package vn.fluxion.fitnesscircle

import android.os.ParcelFileDescriptor
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.core.view.WindowCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** The clock and signal signs must be readable on the theme of the app (006, US6). Changes the theme of the app. */
@RunWith(AndroidJUnit4::class)
class StatusBarTest {
  @Before
  fun start() = phoneIsDark(false)

  @After
  fun restore() {
    ActivityScenario.launch(MainActivity::class.java).use { it.choose("SYSTEM") }
    phoneIsDark(false)
  }

  @Test
  fun theSignsFollowTheThemeOfTheApp() {
    ActivityScenario.launch(MainActivity::class.java).use { app ->
      app.choose("DARK")
      app.waitForSigns(dark = false)
      app.choose("LIGHT")
      app.waitForSigns(dark = true)
      phoneIsDark(true)
      app.staysWithSigns(dark = true)
    }
  }

  @Test
  fun theSignsFollowThePhoneWhenTheAppDoes() {
    ActivityScenario.launch(MainActivity::class.java).use { app ->
      app.choose("SYSTEM")
      phoneIsDark(true)
      app.waitForSigns(dark = false)
      phoneIsDark(false)
      app.waitForSigns(dark = true)
    }
  }

  @Test
  fun aSavedThemeCountsForANewScreen() {
    ActivityScenario.launch(MainActivity::class.java).use { it.choose("DARK") }
    ActivityScenario.launch(MainActivity::class.java).use { app ->
      app.waitForSigns(dark = false)
      phoneIsDark(true)
      phoneIsDark(false)
      app.staysWithSigns(dark = false)
    }
  }

  /** As the settings screen does it. */
  private fun ActivityScenario<MainActivity>.choose(theme: String) {
    waitUntil("The page") { ask("!!window.__TAURI_INTERNALS__ && !!document.querySelector('button')") == "true" }
    ask(
      "window.saved = null; window.__TAURI_INTERNALS__.invoke('settings_update'," +
        " { request: { language: 'SYSTEM', theme: '$theme' } }).then((s) => { window.saved = s.theme })",
    )
    waitUntil("The saved theme $theme") { ask("window.saved") == "\"$theme\"" }
  }

  private fun ActivityScenario<MainActivity>.ask(script: String): String? {
    var answer: String? = null
    onActivity { activity -> find(activity.window.decorView)?.evaluateJavascript(script) { answer = it } }
    repeat(20) {
      if (answer != null) return answer
      Thread.sleep(50)
    }
    return answer
  }

  private fun ActivityScenario<MainActivity>.hasSigns(dark: Boolean): Boolean {
    var result = false
    onActivity {
      val bars = WindowCompat.getInsetsController(it.window, it.window.decorView)
      result = bars.isAppearanceLightStatusBars == dark && bars.isAppearanceLightNavigationBars == dark
    }
    return result
  }

  private fun ActivityScenario<MainActivity>.waitForSigns(dark: Boolean) =
    waitUntil(if (dark) "Dark signs" else "Light signs") { hasSigns(dark) }

  private fun ActivityScenario<MainActivity>.staysWithSigns(dark: Boolean) {
    Thread.sleep(2_000)
    waitForSigns(dark)
  }

  private fun phoneIsDark(dark: Boolean) {
    val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
    val output = automation.executeShellCommand("cmd uimode night ${if (dark) "yes" else "no"}")
    ParcelFileDescriptor.AutoCloseInputStream(output).use { it.readBytes() }
  }

  private fun find(view: View): WebView? = when (view) {
    is WebView -> view
    is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { find(view.getChildAt(it)) }
    else -> null
  }

  private fun waitUntil(what: String, appeared: () -> Boolean) {
    repeat(20) {
      if (appeared()) return
      Thread.sleep(500)
    }
    throw AssertionError("$what did not appear")
  }
}
