package vn.fluxion.fitnesscircle.platform

import android.content.ClipData
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.graphics.PixelFormat
import android.graphics.PorterDuff
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.system.ErrnoException
import android.system.Os
import android.system.OsConstants
import android.util.Size
import androidx.core.content.FileProvider
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.UUID
import kotlin.math.roundToInt
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Its own class, because the app already declares a plain FileProvider and Android merges equal names. */
class CameraFileProvider : FileProvider()

/** Turns a chosen or taken picture into a small upright JPEG without metadata. */
internal class Pictures(
    private val context: Context,
    private val write: (File, ByteArray) -> Unit = ::writeToDisk,
) {
    class Photo(val file: File, val width: Int, val height: Int)

    private val prepared = File(context.noBackupFilesDir, "prepared-pictures")

    /** Must match `res/xml/platform_camera_paths.xml`. */
    private val originals = File(context.filesDir, "platform-camera")

    /** Only one picture is in memory at a time. */
    private val decoding = Mutex()

    /** Asks the camera app for a picture. The app itself needs no camera permission for this. */
    fun cameraIntent(): Intent {
        deleteOriginals()
        createFolder(originals)
        val target = originalUri(File(originals, "${UUID.randomUUID()}.jpg"))
        val grants = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        return Intent(MediaStore.ACTION_IMAGE_CAPTURE)
            .putExtra(MediaStore.EXTRA_OUTPUT, target)
            .addFlags(grants)
            // The grant follows the clip data. The extra alone would not be enough on every version.
            .apply { clipData = ClipData.newRawUri(null, target) }
    }

    /** The picture the camera saved, or null. The original is deleted in every case. */
    suspend fun takeOriginal(accepted: Boolean): Photo? = try {
        if (!accepted) null else prepare(originalUri(originals.listFiles()?.firstOrNull() ?: throw unreadable()))
    } finally {
        deleteOriginals()
    }

    fun deleteOriginals() {
        originals.listFiles()?.forEach { file ->
            // The camera app must not be able to write again under the same address.
            context.revokeUriPermission(originalUri(file), Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            file.delete()
        }
    }

    suspend fun prepare(source: Uri): Photo = decoding.withLock {
        val bitmap = decode(source)
        try {
            save(bitmap)
        } finally {
            bitmap.recycle()
        }
    }

    suspend fun clear() = decoding.withLock {
        deleteOriginals()
        if (prepared.exists() && !prepared.deleteRecursively()) throw IOException("delete")
    }

    private fun originalUri(file: File): Uri =
        FileProvider.getUriForFile(context, "${context.packageName}.platform.camera", file)

    /** ImageDecoder applies the rotation and reduces the picture while it reads. */
    private fun decode(source: Uri): Bitmap {
        // A file address could make the app read its own private files.
        if (source.scheme != ContentResolver.SCHEME_CONTENT) throw unreadable()
        val bitmap = try {
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, source)) { decoder, info, _ ->
                configure(decoder, info.size)
            }
        } catch (_: IOException) {
            throw unreadable()
        } catch (_: RuntimeException) {
            // The app that owns the file can fail in any way, for example when access has ended.
            throw unreadable()
        } catch (_: OutOfMemoryError) {
            throw unreadable()
        }
        // An HDR picture can carry a second image, which would be written together with XMP data.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) bitmap.gainmap = null
        return bitmap
    }

    private fun configure(decoder: ImageDecoder, size: Size) {
        if (size.width.toLong() * size.height > MAX_SOURCE_PIXELS) throw IOException("too large")
        val target = fit(size)
        if (target != size) decoder.setTargetSize(target.width, target.height)
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
        decoder.setPostProcessor { canvas ->
            canvas.drawColor(Color.WHITE, PorterDuff.Mode.DST_OVER)
            PixelFormat.OPAQUE
        }
    }

    private fun save(bitmap: Bitmap): Photo {
        // Written to memory first, because compress() hides the reason when a disk write fails.
        val jpeg = ByteArrayOutputStream()
        if (!bitmap.compress(Bitmap.CompressFormat.JPEG, QUALITY, jpeg)) throw unreadable()
        val file = File(prepared, "${UUID.randomUUID()}.jpg")
        createFolder(prepared)
        try {
            write(file, jpeg.toByteArray())
        } catch (e: IOException) {
            file.delete()
            throw storageFailure(e)
        }
        return Photo(file, bitmap.width, bitmap.height)
    }

    /** Not mkdirs(), because that hides the reason when it fails. */
    private fun createFolder(folder: File) {
        if (folder.isDirectory) return
        try {
            Os.mkdir(folder.path, OsConstants.S_IRWXU)
        } catch (e: ErrnoException) {
            throw storageFailure(e)
        }
    }

    private fun storageFailure(error: Exception): CodedException {
        val number = generateSequence<Throwable>(error) { it.cause }
            .filterIsInstance<ErrnoException>().firstOrNull()?.errno
        val full = number == OsConstants.ENOSPC || number == OsConstants.EDQUOT
        return CodedException(if (full) "STORAGE_FULL" else "IO")
    }

    private fun unreadable() = CodedException("UNREADABLE_PICTURE")

    companion object {
        const val MAX_SIDE = 2048
        private const val QUALITY = 85

        /** Above the largest phone cameras (200 megapixels). Stops small files that unpack to a huge picture. */
        private const val MAX_SOURCE_PIXELS = 250_000_000L

        fun fit(size: Size): Size {
            val longest = maxOf(size.width, size.height)
            if (longest <= MAX_SIDE) return size
            fun scale(side: Int) = (side.toDouble() * MAX_SIDE / longest).roundToInt().coerceAtLeast(1)
            return Size(scale(size.width), scale(size.height))
        }

        private fun writeToDisk(file: File, bytes: ByteArray) = FileOutputStream(file).use {
            it.write(bytes)
            it.fd.sync()
        }
    }
}
