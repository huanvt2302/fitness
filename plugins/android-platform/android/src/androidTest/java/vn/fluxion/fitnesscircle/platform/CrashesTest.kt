package vn.fluxion.fitnesscircle.platform

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.util.concurrent.atomic.AtomicReference
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class CrashesTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val file = File(context.dataDir, Crashes.FILE)

    @After
    fun delete() {
        file.delete()
    }

    @Test
    fun aCrashIsWrittenWithoutItsMessageAndAndroidStillHearsOfIt() {
        val before = Thread.getDefaultUncaughtExceptionHandler()
        val heard = AtomicReference<Throwable>()
        try {
            Thread.setDefaultUncaughtExceptionHandler { _, error -> heard.set(error) }
            Crashes.install(context)
            val error = IllegalStateException("typed words", IllegalArgumentException("secret"))
            Thread { throw error }.apply { start(); join() }
            assertEquals(error, heard.get())
        } finally {
            Thread.setDefaultUncaughtExceptionHandler(before)
        }
        val text = file.readText()
        assertFalse(text, "typed" in text || "secret" in text)
        val problem = JSONObject(text)
        assertEquals("ANDROID", problem.getString("source"))
        assertTrue(problem.getLong("atMs") > 0)
        val place = problem.getString("place")
        assertTrue(place, place.startsWith("java.lang.IllegalArgumentException"))
        assertTrue(place, "CrashesTest.kt:" in place)
        assertTrue(place, place.matches(Regex("[A-Za-z0-9._:$/() ,-]+")))
    }

    @Test
    fun theLastExitCanBeAskedOnEveryVersion() {
        // Nothing, or one that Android remembers from an earlier test.
        Crashes.lastExit(context)?.let { assertTrue(it.getLong("atMs") > 0) }
    }
}
