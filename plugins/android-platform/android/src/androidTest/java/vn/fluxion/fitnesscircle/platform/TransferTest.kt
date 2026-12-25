package vn.fluxion.fitnesscircle.platform

import android.app.Activity
import android.content.Intent
import android.net.Uri
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.io.File
import java.io.FileOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** Saves a folder as one file, and unpacks files that anybody could have made. */
@RunWith(AndroidJUnit4::class)
class TransferTest : DialogTest() {
    private val folder = File(context.cacheDir, "transfer-test")
    private val document = FakeDocuments.document(context.cacheDir)

    @Before
    fun prepare() {
        FakeDocuments.failing = false
        FakeDocuments.cut = false
        FakeDocuments.deleted = 0
        delete()
        folder.mkdirs()
    }

    @After
    fun delete() {
        folder.deleteRecursively()
        document.delete()
    }

    @Test
    fun aFolderBecomesOneFileThatBeginsWithTheExplanation() {
        File(folder, "a.csv").writeText("1")
        File(folder, "routes").mkdirs()
        File(folder, "routes/run.gpx").writeText("2")
        File(folder, "manifest.json").writeText("{}")
        File(folder, "README.txt").writeText("Hello")
        val call = save()
        finishPicker(Activity.RESULT_OK, FakeDocuments.ADDRESS)
        assertTrue(call.answer().getJSONObject("ok").getBoolean("value"))
        call.assertNoAnswer()
        ZipFile(document).use { zip ->
            val names = zip.entries().toList().map { it.name }
            assertEquals(listOf("README.txt", "manifest.json", "a.csv", "routes/run.gpx"), names)
            assertEquals("2", zip.getInputStream(zip.getEntry("routes/run.gpx")).reader().readText())
        }
        assertEquals(0, FakeDocuments.deleted)
        val intent = HostActivity.opened.single()
        assertEquals("mine.zip", intent.getStringExtra(Intent.EXTRA_TITLE))
        assertTrue(intent.getBooleanExtra(Intent.EXTRA_LOCAL_ONLY, false))
    }

    @Test
    fun aFileThatDidNotArriveWholeIsDeletedAndNotCalledSaved() {
        File(folder, "a.csv").writeBytes(ByteArray(100_000) { (it * 31 % 251).toByte() })
        FakeDocuments.cut = true
        assertSaveFails(1)
        FakeDocuments.failing = true
        assertSaveFails(2)
    }

    private fun assertSaveFails(deleted: Int) {
        val call = save()
        finishPicker(Activity.RESULT_OK, FakeDocuments.ADDRESS)
        val answer = call.answer()
        assertEquals("NOT_SAVED", code(answer))
        assertFalse(answer.toString().contains("secret"))
        assertEquals(deleted, FakeDocuments.deleted)
    }

    @Test
    fun closingTheDialogIsNoErrorAndOnlyOneIsOpenAtATime() {
        lateinit var second: Call
        val first = call(saveArguments()) {
            plugin.transferSave(it)
            second = newCall(openArguments()).also { other -> plugin.transferOpen(other.invoke) }
        }
        assertEquals("BUSY", code(second.answer()))
        finishPicker(Activity.RESULT_CANCELED, null)
        assertFalse(first.answer().getJSONObject("ok").getBoolean("value"))
        val third = call(openArguments()) { plugin.transferOpen(it) }
        finishPicker(Activity.RESULT_CANCELED, null)
        assertTrue(third.answer().getJSONObject("ok").isNull("value"))
    }

    @Test
    fun aPhoneWithoutAnAppForFilesSaysSo() {
        HostActivity.nothingInstalled = true
        assertEquals("UNAVAILABLE", code(save().answer()))
        assertEquals("UNAVAILABLE", code(call(openArguments()) { plugin.transferOpen(it) }.answer()))
    }

    @Test
    fun entriesAreStoredUnderNumbersAndTheirNamesOnlyReported() {
        pack("runs/a.gpx" to "1", "social/post.jpg" to "123456", "manifest.json" to "{}")
        val entries = opened().getJSONObject("ok").getJSONArray("value")
        assertEquals(2, entries.length())
        val first = entries.getJSONObject(0)
        assertEquals("runs/a.gpx", first.getString("name"))
        assertEquals(File(folder, "0").path, first.getString("path"))
        assertEquals("{}", File(entries.getJSONObject(1).getString("path")).readText())
        assertEquals(setOf("0", "1"), folder.list().orEmpty().toSet())
    }

    /** Android refuses such a name from version 14 on. Before, only the number is used and the core refuses it. */
    @Test
    fun aNameThatPointsElsewhereWritesNothingThere() {
        pack("../escaped" to "1")
        val answer = opened()
        if (answer.has("error")) assertEquals("UNREADABLE_FILE", code(answer))
        assertFalse(File(folder.parentFile, "escaped").exists())
        assertTrue(folder.list().orEmpty().all { it == "0" })
    }

    @Test
    fun whatIsTooLargeIsNotUnpacked() {
        pack("a" to "x".repeat(1_001))
        assertEquals("one entry", "TOO_LARGE", code(opened()))
        pack("social/a" to "x".repeat(1_001))
        assertEquals("a skipped entry", "TOO_LARGE", code(opened()))
        pack("a" to "x".repeat(900), "b" to "x".repeat(900), "c" to "x".repeat(900))
        assertEquals("all together", "TOO_LARGE", code(opened()))
        pack("a" to "", "b" to "", "c" to "", "d" to "", "e" to "")
        assertEquals("too many", "TOO_LARGE", code(opened()))
        val written = folder.walkTopDown().filter { it.isFile }.sumOf { it.length() }
        assertTrue("$written", written <= 2_000)
    }

    @Test
    fun aDamagedOrForeignFileIsUnreadable() {
        pack("a" to (1..200).joinToString { (it * 7919 % 1000).toString() })
        document.writeBytes(document.readBytes().let { it.copyOf(it.size / 2) })
        assertEquals("UNREADABLE_FILE", code(opened()))
        FakeDocuments.failing = true
        val refused = opened()
        assertEquals("UNREADABLE_FILE", code(refused))
        assertFalse(refused.toString().contains("secret"))
        FakeDocuments.failing = false
        document.writeText("not a ZIP")
        // It has no entries, so the core refuses it as a file that is not ours.
        assertEquals(0, opened().getJSONObject("ok").getJSONArray("value").length())
    }

    @Test
    fun aFileAddressIsRefused() {
        document.writeText("own data")
        assertEquals("UNREADABLE_FILE", code(opened(Uri.fromFile(document))))
        val call = save()
        finishPicker(Activity.RESULT_OK, Uri.fromFile(document))
        assertEquals("NOT_SAVED", code(call.answer()))
        assertEquals("own data", document.readText())
    }

    private fun saveArguments() = JSONObject().put("folder", folder.path).put("name", "mine.zip").toString()

    private fun openArguments() = JSONObject().put("folder", folder.path).put("skip", JSONArray(listOf("social/")))
        .put("maxEntries", 4).put("maxEntryBytes", 1_000).put("maxTotalBytes", 2_000).toString()

    private fun save() = call(saveArguments()) { plugin.transferSave(it) }

    private fun opened(address: Uri = FakeDocuments.ADDRESS): JSONObject {
        val call = call(openArguments()) { plugin.transferOpen(it) }
        finishPicker(Activity.RESULT_OK, address)
        return call.answer()
    }

    private fun code(answer: JSONObject) = answer.getJSONObject("error").getString("code")

    private fun pack(vararg entries: Pair<String, String>) = ZipOutputStream(FileOutputStream(document)).use { zip ->
        for ((name, text) in entries) {
            zip.putNextEntry(ZipEntry(name))
            zip.write(text.toByteArray())
            zip.closeEntry()
        }
    }
}
