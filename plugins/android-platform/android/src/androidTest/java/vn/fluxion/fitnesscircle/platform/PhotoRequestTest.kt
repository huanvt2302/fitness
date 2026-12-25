package vn.fluxion.fitnesscircle.platform

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.provider.MediaStore
import androidx.core.content.FileProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import app.tauri.plugin.Invoke
import java.io.File
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** The way from a tap to the answer, with a stand-in for the system's picker and camera. */
@RunWith(AndroidJUnit4::class)
class PhotoRequestTest : DialogTest() {
    private val originals = File(context.filesDir, "platform-camera")

    @After
    fun deletePictures() {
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
            val call = call(command = command)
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

    private fun samplePicture(): Uri {
        originals.mkdirs()
        return address(File(originals, "sample.jpg")).also(::writePicture)
    }

    private fun writePicture(target: Uri) = checkNotNull(context.contentResolver.openOutputStream(target)).use {
        Bitmap.createBitmap(80, 60, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.JPEG, 90, it)
    }

    private fun address(file: File): Uri =
        FileProvider.getUriForFile(context, "${context.packageName}.platform.camera", file)
}
