package vn.fluxion.fitnesscircle.platform

import android.content.Context
import android.content.res.Configuration
import android.view.View
import android.widget.FrameLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.util.Locale
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** The widget is drawn as the home screen would draw it. */
@RunWith(AndroidJUnit4::class)
class WidgetTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()

    private fun context(language: String, night: Boolean = false): Context {
        val base = instrumentation.targetContext
        val configuration = Configuration(base.resources.configuration)
        configuration.setLocale(Locale.forLanguageTag(language))
        val mode = if (night) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO
        configuration.uiMode = configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK.inv() or mode
        return base.createConfigurationContext(configuration)
    }

    private fun draw(context: Context, json: String?): View {
        lateinit var view: View
        instrumentation.runOnMainSync {
            view = FitnessWidget.views(context, json?.let(::JSONObject)).apply(context, FrameLayout(context))
        }
        return view
    }

    private fun View.text(id: Int) =
        findViewById<TextView>(id).takeIf { it.visibility == View.VISIBLE }?.text?.toString()

    @Test
    fun showsEachChosenLineInBothLanguages() {
        val both = """{"week":{"workouts":1,"minutes":125,"goal":4},
            "plan":{"next":{"title":"Leg day","date":"2026-12-26","localTime":"18:00"}}}"""
        val english = draw(context("en"), both)
        assertEquals("1 workout this week · 125 min", english.text(R.id.widget_week))
        assertEquals("1 of 4", english.text(R.id.widget_target))
        assertEquals(null, english.text(R.id.widget_open))
        val plan = english.text(R.id.widget_plan).orEmpty()
        assertTrue(plan, plan.startsWith("Sat") && "26" in plan && plan.endsWith("18:00 · Leg day"))
        val bar = english.findViewById<ProgressBar>(R.id.widget_bar)
        assertEquals(1 to 4, bar.progress to bar.max)
        // One description for the whole widget, and a tap on it.
        assertEquals("FitnessCircle. 1 workout this week · 125 min. 1 of 4. $plan", english.contentDescription.toString())
        assertTrue(english.isClickable || context("en").packageManager
            .getLaunchIntentForPackage(context("en").packageName) == null)

        val vietnamese = draw(context("vi"), both)
        assertEquals("Tuần này 1 buổi · 125 phút", vietnamese.text(R.id.widget_week))
        assertEquals("1 trên 4", vietnamese.text(R.id.widget_target))
    }

    @Test
    fun showsNothingPersonalWithoutAChoice() {
        val neutral = draw(context("en"), null)
        assertEquals("Open the app", neutral.text(R.id.widget_open))
        for (id in listOf(R.id.widget_week, R.id.widget_plan)) assertEquals(null, neutral.text(id))
        assertEquals(View.GONE, neutral.findViewById<View>(R.id.widget_goal).visibility)

        val plan = draw(context("en"), """{"week":null,"plan":{"next":null}}""")
        assertEquals("Nothing planned", plan.text(R.id.widget_plan))
        assertEquals(null, plan.text(R.id.widget_week))
        // More than the goal fills the bar, and the words keep the number.
        val more = draw(context("en"), """{"week":{"workouts":6,"minutes":9,"goal":4},"plan":null}""")
        assertEquals(4, more.findViewById<ProgressBar>(R.id.widget_bar).progress)
        assertEquals("6 of 4", more.text(R.id.widget_target))
        val none = draw(context("en"), """{"week":{"workouts":0,"minutes":0,"goal":null},"plan":null}""")
        assertEquals(View.GONE, none.findViewById<View>(R.id.widget_goal).visibility)
    }

    @Test
    fun followsLightAndDark() {
        val colors = listOf(false, true).map {
            draw(context("en", it), null).findViewById<TextView>(R.id.widget_open).currentTextColor
        }
        assertNotEquals(colors[0], colors[1])
    }

    @Test
    fun withoutAPlacedWidgetNothingIsRead() {
        val realWords = FitnessWidget.words
        var asked = false
        FitnessWidget.words = { asked = true; null }
        try {
            FitnessWidget.read(instrumentation.targetContext)
        } finally {
            FitnessWidget.words = realWords
        }
        assertEquals(0, FitnessWidget.placed(instrumentation.targetContext))
        assertFalse(asked)
    }
}
