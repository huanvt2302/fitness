package vn.fluxion.fitnesscircle.platform

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.text.format.DateFormat
import android.util.Log
import android.view.View
import android.widget.RemoteViews
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.Executors
import org.json.JSONObject

/** The widget on the home screen. Rust decides what it may show, and only what the person turned on. */
class FitnessWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = inBackground { read(context) }

    internal companion object {
        /** What the widget may say. Tests replace it, because they do not have the Rust library. */
        var words: (Context) -> JSONObject? = { CoreBridge.widget(it, TimeZone.getDefault().id) }

        private val worker = Executors.newSingleThreadExecutor()

        private fun name(context: Context) = ComponentName(context, FitnessWidget::class.java)

        fun canAdd(context: Context) = manager(context)?.isRequestPinAppWidgetSupported == true

        fun placed(context: Context) = manager(context)?.getAppWidgetIds(name(context))?.size ?: 0

        /** `false` when the home screen cannot ask the person. */
        fun add(context: Context) =
            canAdd(context) && manager(context)?.requestPinAppWidget(name(context), null, null) == true

        /** Null on a phone without widgets. */
        private fun manager(context: Context): AppWidgetManager? = AppWidgetManager.getInstance(context)

        /** Returns at once. */
        fun refresh(context: Context) = worker.execute { read(context) }

        /** Call it from a worker thread. One reading after the other, so that the last one shows the newest state. */
        @Synchronized
        fun read(context: Context) {
            if (placed(context) == 0) return
            val widget = try {
                words(context)
            } catch (e: CoreBridge.CoreException) {
                // Nothing personal stays when it is unknown whether it may be shown.
                Log.w("FitnessWidget", "read failed: ${e.code}")
                null
            }
            manager(context)?.updateAppWidget(name(context), views(context, widget))
        }

        fun views(context: Context, widget: JSONObject?): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget)
            val lines = mutableListOf(context.getString(R.string.widget_name))
            fun line(id: Int, text: String?) {
                views.setViewVisibility(id, if (text == null) View.GONE else View.VISIBLE)
                views.setTextViewText(id, text.orEmpty())
                if (text != null) lines += text
            }
            val week = widget?.optJSONObject("week")
            val plan = widget?.optJSONObject("plan")
            line(R.id.widget_open, if (week == null && plan == null) context.getString(R.string.widget_open) else null)
            line(R.id.widget_week, week?.let { weekText(context, it) })
            val goal = week?.takeIf { !it.isNull("goal") }?.getInt("goal")
            views.setViewVisibility(R.id.widget_goal, if (goal == null) View.GONE else View.VISIBLE)
            if (goal != null) {
                val workouts = week.getInt("workouts")
                views.setProgressBar(R.id.widget_bar, goal, workouts.coerceAtMost(goal), false)
                line(R.id.widget_target, context.getString(R.string.widget_goal, workouts, goal))
            }
            line(R.id.widget_plan, plan?.let { planText(context, it.optJSONObject("next")) })
            views.setContentDescription(android.R.id.background, lines.joinToString(". "))
            openApp(context)?.let { views.setOnClickPendingIntent(android.R.id.background, it) }
            return views
        }

        private fun weekText(context: Context, week: JSONObject): String {
            val workouts = week.getInt("workouts")
            return context.resources.getQuantityString(R.plurals.widget_week, workouts, workouts, week.getInt("minutes"))
        }

        /** Never "today", because the text can be an hour old. */
        private fun planText(context: Context, next: JSONObject?): String {
            if (next == null) return context.getString(R.string.widget_no_plan)
            val locale = context.resources.configuration.locales[0]
            // The date has no time zone, so it is read and written in the same one.
            val utc = TimeZone.getTimeZone("UTC")
            val date = SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).apply { timeZone = utc }
                .parse(next.getString("date")) ?: return context.getString(R.string.widget_no_plan)
            val day = SimpleDateFormat(DateFormat.getBestDateTimePattern(locale, "EEEdMMM"), locale)
                .apply { timeZone = utc }.format(date)
            return context.getString(R.string.widget_plan, day, next.getString("localTime"), next.getString("title"))
        }
    }
}
