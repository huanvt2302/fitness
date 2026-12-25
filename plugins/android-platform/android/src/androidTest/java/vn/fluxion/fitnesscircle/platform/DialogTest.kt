package vn.fluxion.fitnesscircle.platform

import android.content.Intent
import android.net.Uri
import androidx.lifecycle.Lifecycle
import androidx.test.platform.app.InstrumentationRegistry
import app.tauri.plugin.Invoke
import app.tauri.plugin.PluginManager
import com.fasterxml.jackson.databind.ObjectMapper
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertNull
import org.junit.Before

/** Calls commands of the plugin, with a stand-in for the screen of Android that they open. */
abstract class DialogTest {
    protected val instrumentation = checkNotNull(InstrumentationRegistry.getInstrumentation())
    protected val context = checkNotNull(instrumentation.targetContext)
    internal lateinit var plugin: PlatformPlugin

    protected class Call(val invoke: Invoke, private val answers: LinkedBlockingQueue<JSONObject>) {
        fun answer(): JSONObject = checkNotNull(answers.poll(10, TimeUnit.SECONDS)) { "no answer" }

        fun assertNoAnswer() = assertNull(answers.poll(1_500, TimeUnit.MILLISECONDS))
    }

    @Before
    fun open() {
        HostActivity.nothingInstalled = false
        HostActivity.opened.clear()
        openHost()
        instrumentation.runOnMainSync {
            plugin = PlatformPlugin(host())
            PluginManager.load(null, "platform", plugin, "{}")
        }
    }

    @After
    fun close() {
        instrumentation.runOnMainSync {
            FakePickerActivity.current?.finish()
            HostActivity.current?.finish()
        }
        HostActivity.current = null
    }

    protected fun newCall(arguments: String = "{}"): Call {
        val answers = LinkedBlockingQueue<JSONObject>()
        val send = { id: Long, data: String ->
            answers.add(JSONObject().put(if (id == 0L) "ok" else "error", JSONObject(data)))
            Unit
        }
        return Call(Invoke(1, "test", 0, 1, send, arguments, ObjectMapper()), answers)
    }

    /** Commands run on the main thread, as in the app. */
    protected fun call(arguments: String = "{}", command: (Invoke) -> Unit) =
        newCall(arguments).also { instrumentation.runOnMainSync { command(it.invoke) } }

    protected fun finishPicker(code: Int, data: Uri?) {
        val picker = waitFor { FakePickerActivity.current }
        instrumentation.runOnMainSync {
            picker.setResult(code, data?.let { Intent().setData(it) })
            picker.finish()
        }
        waitFor { picker.takeIf { it.isDestroyed } }
    }

    protected fun host(): HostActivity = checkNotNull(HostActivity.current)

    protected fun openHost() {
        HostActivity.current = null
        context.startActivity(Intent(context, HostActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        waitFor { HostActivity.current?.takeIf { it.lifecycle.currentState == Lifecycle.State.RESUMED } }
    }

    protected fun <T : Any> waitFor(read: () -> T?): T {
        repeat(100) {
            read()?.let { return it }
            Thread.sleep(100)
        }
        error("timed out")
    }
}
