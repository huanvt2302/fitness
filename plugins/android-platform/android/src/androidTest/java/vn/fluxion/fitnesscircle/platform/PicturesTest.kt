package vn.fluxion.fitnesscircle.platform

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Gainmap
import android.graphics.Paint
import android.media.ExifInterface
import android.net.Uri
import android.os.Build
import android.os.Debug
import android.system.ErrnoException
import android.system.OsConstants
import android.util.Size
import androidx.core.content.FileProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.io.IOException
import kotlin.math.abs
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** Uses synthetic pictures of four colored quarters, with an invented position. */
@RunWith(AndroidJUnit4::class)
class PicturesTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext
    private val pictures = Pictures(context)
    private val originals = File(context.filesDir, "platform-camera")
    private val prepared = File(context.noBackupFilesDir, "prepared-pictures")

    @Before
    fun prepareFolder() {
        clean()
        originals.mkdirs()
    }

    @After
    fun clean() = runBlocking { pictures.clear() }

    @Test
    fun everyRotationIsAppliedAndEveryMetadataIsRemoved() {
        // Colors at top left, top right, bottom right, bottom left for the EXIF orientations 1 to 8.
        val expected = listOf("RGYB", "GRBY", "YBRG", "BYGR", "RBYG", "BRGY", "YGRB", "GYBR")
        for ((index, colors) in expected.withIndex()) {
            val orientation = index + 1
            val source = jpeg(quarters(400, 300), orientation)
            assertTrue("the source must hold a position", ExifInterface(source.path).getLatLong(FloatArray(2)))
            val photo = prepare(source)
            val turned = orientation >= 5
            val size = if (turned) Size(300, 400) else Size(400, 300)
            assertEquals("size $orientation", size, Size(photo.width, photo.height))
            assertEquals("orientation $orientation", colors, corners(photo))
            assertClean(photo)
        }
    }

    @Test
    fun aHeicPictureIsRotatedAndCleaned() {
        val source = File(originals, "a.heic")
        InstrumentationRegistry.getInstrumentation().context.assets.open("rotated-with-gps.heic")
            .use { input -> source.outputStream().use(input::copyTo) }
        val photo = prepare(source)
        assertEquals(Size(300, 400), Size(photo.width, photo.height))
        assertEquals("BRGY", corners(photo))
        assertClean(photo)
    }

    @Test
    @Suppress("DEPRECATION")
    fun webpIsRead() {
        val source = file("a.webp") { quarters(200, 100).compress(Bitmap.CompressFormat.WEBP, 90, it) }
        assertEquals("RGYB", corners(prepare(source)))
    }

    @Test
    fun transparencyBecomesWhite() {
        val bitmap = Bitmap.createBitmap(100, 100, Bitmap.Config.ARGB_8888)
        Canvas(bitmap).drawRect(0f, 0f, 50f, 100f, Paint().apply { color = Color.RED })
        val photo = prepare(file("a.png") { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) })
        assertEquals("RWWR", corners(photo))
        assertClean(photo)
    }

    @Test
    fun aHugePictureIsReducedWithoutLoadingItWhole() {
        // 48 megapixels would need 192 MB.
        val source = file("big.jpg") {
            val bitmap = quarters(8000, 6000, Bitmap.Config.RGB_565)
            bitmap.compress(Bitmap.CompressFormat.JPEG, 80, it)
            bitmap.recycle()
        }
        Runtime.getRuntime().gc()
        val before = Debug.getNativeHeapSize()
        val photo = prepare(source)
        val grown = Debug.getNativeHeapSize() - before
        assertEquals(Size(2048, 1536), Size(photo.width, photo.height))
        assertEquals("RGYB", corners(photo))
        assertTrue("native heap grew by $grown", grown < 120L * 1024 * 1024)
    }

    @Test
    fun theSizeKeepsItsShapeAndIsNeverZeroOrEnlarged() {
        assertEquals(Size(2048, 1536), Pictures.fit(Size(4000, 3000)))
        assertEquals(Size(1536, 2048), Pictures.fit(Size(3000, 4000)))
        assertEquals(Size(2048, 1), Pictures.fit(Size(60_000, 10)))
        assertEquals(Size(2048, 2048), Pictures.fit(Size(2048, 2048)))
        assertEquals(Size(10, 20), Pictures.fit(Size(10, 20)))
    }

    @Test
    fun anHdrPictureLosesItsSecondImage() {
        assumeTrue(Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
        val bitmap = quarters(400, 300).apply { gainmap = Gainmap(quarters(100, 75)) }
        val source = file("hdr.jpg") { bitmap.compress(Bitmap.CompressFormat.JPEG, 95, it) }
        assertTrue("the source must be HDR", BitmapFactory.decodeFile(source.path).hasGainmap())
        val photo = prepare(source)
        assertFalse(BitmapFactory.decodeFile(photo.file.path).hasGainmap())
        assertClean(photo)
    }

    @Test
    fun filesThatAreNotPicturesAreRefused() {
        val whole = jpeg(quarters(400, 300), 1).readBytes()
        val sources = mapOf(
            "empty" to ByteArray(0),
            "text" to "not a picture".toByteArray(),
            "header" to whole.copyOf(40),
            "cut" to whole.copyOf(whole.size / 2),
        )
        for ((name, bytes) in sources) {
            val source = file(name) { it.write(bytes) }
            assertEquals(name, "UNREADABLE_PICTURE", code { pictures.prepare(uri(source)) })
        }
        assertTrue(prepared.listFiles().isNullOrEmpty())
    }

    @Test
    fun missingFilesAndForeignAddressesAreRefused() {
        val source = jpeg(quarters(40, 30), 1)
        val addresses = listOf(
            uri(File(originals, "missing.jpg")),
            Uri.fromFile(source),
            Uri.parse("content://missing.example.test/picture"),
        )
        for (address in addresses) assertEquals("UNREADABLE_PICTURE", code { pictures.prepare(address) })
    }

    @Test
    fun fullStorageIsReportedAndLeavesNoFile() {
        val source = uri(jpeg(quarters(40, 30), 1))
        for ((number, expected) in listOf(OsConstants.ENOSPC to "STORAGE_FULL", OsConstants.EIO to "IO")) {
            val failing = Pictures(context) { file, _ ->
                file.writeBytes(byteArrayOf(1))
                throw IOException("write failed", ErrnoException("write", number))
            }
            assertEquals(expected, code { failing.prepare(source) })
            assertTrue(prepared.listFiles().isNullOrEmpty())
        }
    }

    @Test
    fun picturesPreparedTogetherDoNotMix() = runBlocking {
        val sources = listOf(jpeg(quarters(400, 300), 1), jpeg(quarters(300, 400), 3))
        val photos = sources.map { async { pictures.prepare(uri(it)) } }.awaitAll()
        assertEquals(listOf("RGYB", "YBRG"), photos.map(::corners))
        assertEquals(2, prepared.listFiles()?.size)
    }

    @Test
    fun theCameraOriginalIsAlwaysDeleted() = runBlocking {
        fun shoot() {
            assertNotNull(pictures.cameraIntent().clipData)
            // A camera app writes through the address it was given.
            val target = FileProvider.getUriForFile(context, AUTHORITY, File(originals, "shot.jpg"))
            context.contentResolver.openOutputStream(target)?.use { out ->
                quarters(400, 300).compress(Bitmap.CompressFormat.JPEG, 90, out)
            }
            assertEquals(1, originals.listFiles()?.size)
        }
        shoot()
        assertEquals("RGYB", pictures.takeOriginal(accepted = true)?.let(::corners))
        assertTrue(originals.listFiles().isNullOrEmpty())
        shoot()
        assertNull(pictures.takeOriginal(accepted = false))
        assertTrue(originals.listFiles().isNullOrEmpty())
        // The camera said yes, but saved nothing.
        assertEquals("UNREADABLE_PICTURE", code { pictures.takeOriginal(accepted = true) })
        shoot()
        pictures.clear()
        assertTrue(originals.listFiles().isNullOrEmpty() && !prepared.exists())
    }

    @Test
    fun onlyTheCameraFolderIsShared() {
        assertThrows(IllegalArgumentException::class.java) {
            FileProvider.getUriForFile(context, AUTHORITY, File(prepared, "a.jpg"))
        }
    }

    private fun prepare(source: File) = runBlocking { pictures.prepare(uri(source)) }

    private fun code(work: suspend () -> Unit): String =
        assertThrows(CodedException::class.java) { runBlocking { work() } }.code

    private fun uri(file: File): Uri = FileProvider.getUriForFile(context, AUTHORITY, file)

    private fun file(name: String, write: (java.io.OutputStream) -> Unit) =
        File(originals, name).apply { outputStream().use(write) }

    private fun quarters(width: Int, height: Int, config: Bitmap.Config = Bitmap.Config.ARGB_8888): Bitmap {
        val bitmap = Bitmap.createBitmap(width, height, config)
        val canvas = Canvas(bitmap)
        val (x, y) = width / 2f to height / 2f
        fun fill(left: Float, top: Float, color: Int) =
            canvas.drawRect(left, top, left + x, top + y, Paint().apply { this.color = color })
        fill(0f, 0f, Color.RED)
        fill(x, 0f, Color.GREEN)
        fill(0f, y, Color.BLUE)
        fill(x, y, Color.YELLOW)
        return bitmap
    }

    private fun jpeg(bitmap: Bitmap, orientation: Int): File {
        val file = file("$orientation-${bitmap.width}.jpg") { bitmap.compress(Bitmap.CompressFormat.JPEG, 95, it) }
        ExifInterface(file.path).apply {
            setAttribute(ExifInterface.TAG_ORIENTATION, orientation.toString())
            setAttribute(ExifInterface.TAG_GPS_LATITUDE, "1/1,30/1,0/1")
            setAttribute(ExifInterface.TAG_GPS_LATITUDE_REF, "N")
            setAttribute(ExifInterface.TAG_GPS_LONGITUDE, "2/1,30/1,0/1")
            setAttribute(ExifInterface.TAG_GPS_LONGITUDE_REF, "E")
            setAttribute(ExifInterface.TAG_MAKE, "Synthetic")
            saveAttributes()
        }
        return file
    }

    /** Top left, top right, bottom right, bottom left. */
    private fun corners(photo: Pictures.Photo): String {
        val bitmap = BitmapFactory.decodeFile(photo.file.path)
        assertEquals(Size(photo.width, photo.height), Size(bitmap.width, bitmap.height))
        val (right, bottom) = bitmap.width * 3 / 4 to bitmap.height * 3 / 4
        val (left, top) = bitmap.width / 4 to bitmap.height / 4
        return listOf(left to top, right to top, right to bottom, left to bottom)
            .joinToString("") { (x, y) -> name(bitmap.getPixel(x, y)) }
    }

    private fun name(color: Int): String = NAMES.entries.firstOrNull { (known, _) ->
        listOf<(Int) -> Int>(Color::red, Color::green, Color::blue).all { abs(it(color) - it(known)) < 40 }
    }?.value ?: "?"

    /** Only JPEG's own segments and the sRGB color profile may be present, and nothing after the picture. */
    private fun assertClean(photo: Pictures.Photo) {
        val bytes = photo.file.readBytes()
        val text = String(bytes, Charsets.ISO_8859_1)
        var at = 2
        while (true) {
            assertEquals(0xFF, bytes[at].toInt() and 0xFF)
            val marker = bytes[at + 1].toInt() and 0xFF
            if (marker == 0xDA) break
            val isProfile = marker == 0xE2 && text.startsWith("ICC_PROFILE", at + 4)
            val isExtra = marker in 0xE1..0xEF || marker == 0xFE
            assertTrue("segment ${marker.toString(16)}", !isExtra || isProfile)
            at += 2 + ((bytes[at + 2].toInt() and 0xFF) shl 8) + (bytes[at + 3].toInt() and 0xFF)
        }
        assertEquals("data after the picture", bytes.size - 2, text.indexOf("\u00FF\u00D9", at))
        for (word in listOf("Exif", "Synthetic", "ns.adobe.com")) assertFalse(word, text.contains(word))
        assertFalse(ExifInterface(photo.file.path).getLatLong(FloatArray(2)))
    }

    private companion object {
        val AUTHORITY = "${InstrumentationRegistry.getInstrumentation().targetContext.packageName}.platform.camera"
        val NAMES = mapOf(
            Color.RED to "R", Color.GREEN to "G", Color.BLUE to "B", Color.YELLOW to "Y", Color.WHITE to "W",
        )
    }
}
