package vn.fluxion.fitnesscircle.platform

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.provider.MediaStore
import androidx.core.content.FileProvider
import androidx.lifecycle.Lifecycle
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.tauri.plugin.Invoke
import app.tauri.plugin.PluginManager
import com.fasterxml.jackson.databind.ObjectMapper
import java.io.File
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** The way from a tap to the answer, with a stand-in for the system's picker and camera. */
@RunWith(AndroidJUnit4::class)
class PhotoRequestTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val originals = File(context.filesDir, "platform-camera")
    private lateinit var plugin: PlatformPlugin

    private class Call(val invoke: Invoke, private val answers: LinkedBlockingQueue<JSONObject>) {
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
        File(context.noBackupFilesDir, "prepared-pictures").deleteRecursively()
        originals.deleteRecursively()
    }

    @Test
    fun aChosenPictureIsReturnedOnce() {
        val call = call { plugin.photoPick(it) }
        finishPicker(Activity.RESULT_OK, samplePicture())
        assertPicture(call.answer())
        call.assertNoAnswer()
    }

    @Test
    fun closingThePickerOrCameraGivesNull() {
        for (command in listOf<(Invoke) -> Unit>({ plugin.photoPick(it) }, { plugin.photoCapture(it) })) {
            val call = call(command)
            finishPicker(Activity.RESULT_CANCELED, null)
            assertTrue(call.answer().getJSONObject("ok").isNull("value"))
        }
    }

    @Test
    fun aRecreatedActivityStillGetsTheAnswer() {
        val call = call { plugin.photoPick(it) }
        waitFor { FakePickerActivity.current }
        val before = host()
        instrumentation.runOnMainSync { before.recreate() }
        waitFor { HostActivity.current.takeIf { it !== before } }
        call.assertNoAnswer()
        assertNotSame(before, host())
        finishPicker(Activity.RESULT_OK, samplePicture())
        assertPicture(call.answer())
        call.assertNoAnswer()
    }

    @Test
    fun aSecondTapIsRefusedAndTheFirstContinues() {
        lateinit var second: Call
        val first = call {
            plugin.photoPick(it)
            second = newCall().also { other -> plugin.photoCapture(other.invoke) }
        }
        assertEquals("BUSY", second.answer().getJSONObject("error").getString("code"))
        assertEquals(1, HostActivity.opened.size)
        finishPicker(Activity.RESULT_OK, samplePicture())
        assertPicture(first.answer())
        val third = call { plugin.photoPick(it) }
        finishPicker(Activity.RESULT_CANCELED, null)
        assertTrue(third.answer().getJSONObject("ok").isNull("value"))
    }

    @Test
    fun aPhoneWithoutACameraAppSaysSoAndCanStillChoose() {
        HostActivity.nothingInstalled = true
        val camera = call { plugin.photoCapture(it) }
        assertEquals("UNAVAILABLE", camera.answer().getJSONObject("error").getString("code"))
        HostActivity.nothingInstalled = false
        val picker = call { plugin.photoPick(it) }
        finishPicker(Activity.RESULT_OK, samplePicture())
        assertPicture(picker.answer())
    }

    @Test
    fun theCameraWritesToTheGivenAddressAndTheOriginalIsDeleted() {
        val call = call { plugin.photoCapture(it) }
        waitFor { FakePickerActivity.current }
        val intent = HostActivity.opened.single()
        assertEquals(MediaStore.ACTION_IMAGE_CAPTURE, intent.action)
        @Suppress("DEPRECATION")
        val target = intent.getParcelableExtra<Uri>(MediaStore.EXTRA_OUTPUT)
        assertEquals(target, intent.clipData?.getItemAt(0)?.uri)
        writePicture(checkNotNull(target))
        finishPicker(Activity.RESULT_OK, null)
        assertPicture(call.answer())
        assertTrue(originals.listFiles().isNullOrEmpty())
    }

    @Test
    fun aDamagedFileGivesItsOwnCode() {
        val file = File(originals.apply { mkdirs() }, "a.txt").apply { writeText("not a picture") }
        val call = call { plugin.photoPick(it) }
        finishPicker(Activity.RESULT_OK, address(file))
        assertEquals("UNREADABLE_PICTURE", call.answer().getJSONObject("error").getString("code"))
    }

    @Test
    fun anActivityThatWasClosedForGoodDoesNotBlockTheNextPicture() {
        val lost = call { plugin.photoPick(it) }
        waitFor { FakePickerActivity.current }
        val old = host()
        instrumentation.runOnMainSync {
            old.finish()
            FakePickerActivity.current?.finish()
        }
        waitFor { old.takeIf { it.isDestroyed } }
        openHost()
        assertTrue(lost.answer().getJSONObject("ok").isNull("value"))
        val next = call { plugin.photoPick(it) }
        finishPicker(Activity.RESULT_OK, samplePicture())
        assertPicture(next.answer())
        lost.assertNoAnswer()
    }

    private fun assertPicture(answer: JSONObject) {
        val photo = answer.getJSONObject("ok").getJSONObject("value")
        assertEquals(80 to 60, photo.getInt("width") to photo.getInt("height"))
        assertTrue(File(photo.getString("path")).isFile)
    }

    private fun newCall(): Call {
        val answers = LinkedBlockingQueue<JSONObject>()
        val send = { id: Long, data: String ->
            answers.add(JSONObject().put(if (id == 0L) "ok" else "error", JSONObject(data)))
            Unit
        }
        return Call(Invoke(1, "test", 0, 1, send, "{}", ObjectMapper()), answers)
    }

    /** Commands run on the main thread, as in the app. */
    private fun call(command: (Invoke) -> Unit) =
        newCall().also { instrumentation.runOnMainSync { command(it.invoke) } }

    private fun samplePicture(): Uri {
        originals.mkdirs()
        return address(File(originals, "sample.jpg")).also(::writePicture)
    }

    private fun writePicture(target: Uri) = checkNotNull(context.contentResolver.openOutputStream(target)).use {
        Bitmap.createBitmap(80, 60, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.JPEG, 90, it)
    }

    private fun address(file: File): Uri =
        FileProvider.getUriForFile(context, "${context.packageName}.platform.camera", file)

    private fun finishPicker(code: Int, picture: Uri?) {
        val picker = waitFor { FakePickerActivity.current }
        instrumentation.runOnMainSync {
            picker.setResult(code, picture?.let { Intent().setData(it) })
            picker.finish()
        }
        waitFor { picker.takeIf { it.isDestroyed } }
    }

    private fun host(): HostActivity = checkNotNull(HostActivity.current)

    private fun openHost() {
        HostActivity.current = null
        context.startActivity(Intent(context, HostActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        waitFor { HostActivity.current?.takeIf { it.lifecycle.currentState == Lifecycle.State.RESUMED } }
    }

    private fun <T : Any> waitFor(read: () -> T?): T {
        repeat(100) {
            read()?.let { return it }
            Thread.sleep(100)
        }
        error("timed out")
    }
}
