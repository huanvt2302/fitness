package vn.fluxion.fitnesscircle.platform

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.text.format.DateFormat
import android.util.Log
import android.view.View
import android.widget.RemoteViews
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.Executors
import org.json.JSONObject

/** The widget on the home screen. Rust decides what it may show, and only what the person did not turn off. */
class FitnessWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = inBackground { read(context) }

    /** Another size can need another arrangement. */
    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        inBackground { read(context) }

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
            val manager = manager(context) ?: return
            for (id in manager.getAppWidgetIds(name(context))) {
                val options = manager.getAppWidgetOptions(id)
                // 0 where the home screen does not tell its size.
                val width = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH)
                val height = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT)
                manager.updateAppWidget(id, views(context, widget, width in 1..<WIDE_DP, height in 1..<HIGH_DP))
            }
        }

        private const val WIDE_DP = 190
        private const val HIGH_DP = 100

        /** `narrow`: only the companion and the streak. `low`: no place for more than two lines next to it. */
        fun views(context: Context, widget: JSONObject?, narrow: Boolean = false, low: Boolean = false): RemoteViews {
            val companion = widget?.optJSONObject("companion")
            val layout = when {
                companion == null -> R.layout.widget
                narrow -> R.layout.widget_pet_small
                else -> R.layout.widget_pet
            }
            val views = RemoteViews(context.packageName, layout)
            val lines = mutableListOf(context.getString(R.string.widget_name))
            fun line(id: Int, text: String?) {
                views.setViewVisibility(id, if (text == null) View.GONE else View.VISIBLE)
                views.setTextViewText(id, text.orEmpty())
                if (text != null) lines += text
            }
            val hasRoom = companion == null || !(narrow || low)
            val week = widget?.optJSONObject("week")?.takeIf { hasRoom }
            val plan = widget?.optJSONObject("plan")?.takeIf { hasRoom }
            if (companion != null) {
                lines += context.getString(R.string.widget_level, companion.getInt("level"))
                line(R.id.widget_streak, streakText(context, companion.getInt("streak")))
                // The number of workouts says enough, and large text fills a low widget with one line.
                val hasSecondLine = week == null && !narrow && !(low && context.resources.configuration.fontScale > 1.3f)
                line(R.id.widget_left, if (hasSecondLine) leftText(context, companion) else null)
                val picture = picture(companion.getString("species"), companion.getInt("stage"))
                views.setImageViewResource(R.id.widget_companion, picture)
                paint(context, views, companion.getInt("color"))
            }
            line(R.id.widget_open, if (companion == null && week == null && plan == null) context.getString(R.string.widget_open) else null)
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

        /** The home screen keeps the views, so each color is set every time, also the plain one. */
        private fun paint(context: Context, views: RemoteViews, color: Int) {
            val background = when (color) {
                1 -> R.drawable.widget_streak_1
                2 -> R.drawable.widget_streak_2
                3 -> R.drawable.widget_streak_3
                4 -> R.drawable.widget_streak_4
                5 -> R.drawable.widget_streak_5
                else -> R.drawable.widget_background
            }
            val (ink, bar, track) = when (color) {
                1, 2, 3, 4 -> Triple(R.color.streak_light, R.color.streak_light, R.color.streak_track_light)
                5 -> Triple(R.color.streak_dark, R.color.streak_dark, R.color.streak_track_dark)
                else -> Triple(R.color.widget_ink, R.color.widget_accent, R.color.widget_track)
            }
            views.setInt(android.R.id.background, "setBackgroundResource", background)
            val texts =
                listOf(R.id.widget_streak, R.id.widget_left, R.id.widget_week, R.id.widget_target, R.id.widget_plan)
            for (id in texts) {
                // From Android 12 on, the home screen itself follows light and dark.
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) views.setColor(id, "setTextColor", ink)
                else views.setTextColor(id, context.getColor(ink))
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                views.setColorStateList(R.id.widget_bar, "setProgressTintList", bar)
                views.setColorStateList(R.id.widget_bar, "setProgressBackgroundTintList", track)
            } else {
                // Older ones cannot color it. The words next to it say the same.
                views.setViewVisibility(R.id.widget_bar, View.GONE)
            }
        }

        /** Named one by one, so that the build keeps them. */
        private fun picture(species: String, stage: Int) = when (species) {
            "SQUIRREL" -> listOf(R.drawable.companion_squirrel_1, R.drawable.companion_squirrel_2, R.drawable.companion_squirrel_3)
            "RACCOON" -> listOf(R.drawable.companion_raccoon_1, R.drawable.companion_raccoon_2, R.drawable.companion_raccoon_3)
            "BEAR" -> listOf(R.drawable.companion_bear_1, R.drawable.companion_bear_2, R.drawable.companion_bear_3)
            "WOLF" -> listOf(R.drawable.companion_wolf_1, R.drawable.companion_wolf_2, R.drawable.companion_wolf_3)
            "TIGER" -> listOf(R.drawable.companion_tiger_1, R.drawable.companion_tiger_2, R.drawable.companion_tiger_3)
            "DRAGON" -> listOf(R.drawable.companion_dragon_1, R.drawable.companion_dragon_2, R.drawable.companion_dragon_3)
            else -> listOf(R.drawable.companion_fox_1, R.drawable.companion_fox_2, R.drawable.companion_fox_3)
        }[stage.coerceIn(1, 3) - 1]

        private fun streakText(context: Context, streak: Int) =
            if (streak == 0) context.getString(R.string.widget_streak_none)
            else context.resources.getQuantityString(R.plurals.widget_streak, streak, streak)

        private fun leftText(context: Context, companion: JSONObject): String {
            val days = companion.getInt("daysLeft")
            val text = if (companion.getInt("streak") == 0) R.plurals.widget_days_left else R.plurals.widget_keep
            return if (days == 0) context.getString(R.string.widget_week_done)
            else context.resources.getQuantityString(text, days, days)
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
