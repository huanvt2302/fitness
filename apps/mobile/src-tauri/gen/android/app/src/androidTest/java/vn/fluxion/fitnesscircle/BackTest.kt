package vn.fluxion.fitnesscircle

import android.app.Activity
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** Needs an app without a signed-in account: the last button of its first screen opens the terms. */
@RunWith(AndroidJUnit4::class)
class BackTest {
  /** The process lives on after the app was left, and Android then creates a new activity in it. */
  @Test
  fun backReturnsToTheScreenBeforeAlsoAfterTheAppWasLeftAndOpenedAgain() {
    repeat(2) {
      ActivityScenario.launch(MainActivity::class.java).use { app ->
        waitUntil("The second screen") {
          app.onActivity { activity -> page(activity)?.let(::tapLastButton) }
          app.canGoBack()
        }
        app.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        waitUntil("The first screen") { app.state == Lifecycle.State.DESTROYED || !app.canGoBack() }
        assertEquals(Lifecycle.State.RESUMED, app.state)
      }
    }
  }

  private fun ActivityScenario<MainActivity>.canGoBack(): Boolean {
    var result = false
    onActivity { result = page(it)?.canGoBack() == true }
    return result
  }

  /** Only a touch counts: the WebView does not go back to a page that nobody has touched. */
  private fun tapLastButton(page: WebView) {
    val middle = "(() => { const b = [...document.querySelectorAll('button')].pop()?.getBoundingClientRect();" +
      " return b && [b.x + b.width / 2, b.y + b.height / 2].map((v) => v * devicePixelRatio).join(' ') })()"
    page.evaluateJavascript(middle) { answer ->
      val (x, y) = answer.trim('"').split(' ').mapNotNull(String::toFloatOrNull).takeIf { it.size == 2 }
        ?: return@evaluateJavascript
      val now = SystemClock.uptimeMillis()
      for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
        val event = MotionEvent.obtain(now, now, action, x, y, 0)
        page.dispatchTouchEvent(event)
        event.recycle()
      }
    }
  }

  private fun page(activity: Activity) = find(activity.window.decorView)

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
