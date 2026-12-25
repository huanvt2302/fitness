package vn.fluxion.fitnesscircle.platform

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import android.system.ErrnoException
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/** Puts a folder that Rust has prepared into one ZIP file at a place that the person chose, and back. */
internal class Transfer(private val context: Context) {
    class Limits(val skip: List<String>, val entries: Int, val entryBytes: Long, val totalBytes: Long)

    class Entry(val name: String, val file: File, val bytes: Long)

    fun saveIntent(name: String): Intent = Intent(Intent.ACTION_CREATE_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType("application/zip")
        .putExtra(Intent.EXTRA_TITLE, name)
        .putExtra(Intent.EXTRA_LOCAL_ONLY, true)

    fun openIntent(): Intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType("*/*")
        // Some apps for files do not know the type of a ZIP.
        .putExtra(
            Intent.EXTRA_MIME_TYPES,
            arrayOf("application/zip", "application/x-zip-compressed", "application/octet-stream"),
        )

    /** Counts as saved only when the whole document can be read again. After any error it is deleted. */
    fun save(folder: File, target: Uri) {
        try {
            requireContent(target)
            val files = folder.walkTopDown().filter { it.isFile }.map { it.relativeTo(folder).path to it }
                .sortedWith(compareBy({ FIRST.indexOf(it.first).let { i -> if (i < 0) FIRST.size else i } }, { it.first }))
                .toList()
            val output = context.contentResolver.openOutputStream(target, "w") ?: throw IOException("document")
            output.use { pack(files, it) }
            val input = context.contentResolver.openInputStream(target) ?: throw IOException("document")
            if (input.use(::countReadable) != files.size) throw IOException("entries")
        } catch (e: Exception) {
            delete(target)
            throw if (e is CodedException) e else CodedException(if (isFull(e)) "STORAGE_FULL" else "NOT_SAVED")
        }
    }

    private fun pack(files: List<Pair<String, File>>, output: OutputStream) =
        ZipOutputStream(output.buffered()).use { zip ->
            for ((name, file) in files) {
                zip.putNextEntry(ZipEntry(name))
                file.inputStream().use { it.copyTo(zip) }
                zip.closeEntry()
            }
        }

    /** Reading an entry to its end checks its checksum. */
    private fun countReadable(input: InputStream): Int = ZipInputStream(input.buffered()).use { zip ->
        val buffer = ByteArray(BUFFER)
        var count = 0
        while (zip.nextEntry != null) {
            while (zip.read(buffer) >= 0) Unit
            count++
        }
        count
    }

    private fun delete(target: Uri) {
        try {
            DocumentsContract.deleteDocument(context.contentResolver, target)
        } catch (_: Exception) {
            // The place may not allow it, or is not there any more.
        }
    }

    /**
     * Stores the entries as `0`, `1`, `2` and so on, because a name in the file could point anywhere. The sizes
     * in the file are not trusted either: the limits count what is really read.
     */
    fun open(source: Uri, folder: File, limits: Limits): List<Entry> {
        val input = try {
            requireContent(source)
            context.contentResolver.openInputStream(source) ?: throw unreadable()
        } catch (_: Exception) {
            throw unreadable()
        }
        return try {
            ZipInputStream(input.buffered()).use { unpack(it, folder, limits) }
        } catch (e: CodedException) {
            throw e
        } catch (_: Exception) {
            // Damaged, or the app that owns the document failed.
            throw unreadable()
        }
    }

    private fun unpack(zip: ZipInputStream, folder: File, limits: Limits): List<Entry> {
        val entries = mutableListOf<Entry>()
        var seen = 0
        var total = 0L
        while (true) {
            val entry = zip.nextEntry ?: return entries
            if (++seen > limits.entries) throw tooLarge()
            if (entry.isDirectory || limits.skip.any(entry.name::startsWith)) {
                copy(zip, null, limits.entryBytes)
                continue
            }
            val file = File(folder, entries.size.toString())
            val left = minOf(limits.entryBytes, limits.totalBytes - total)
            val bytes = writing { FileOutputStream(file) }.use { copy(zip, it, left) }
            total += bytes
            entries += Entry(entry.name, file, bytes)
        }
    }

    private fun copy(from: InputStream, to: OutputStream?, most: Long): Long {
        val buffer = ByteArray(BUFFER)
        var bytes = 0L
        while (true) {
            val read = from.read(buffer)
            if (read < 0) return bytes
            bytes += read
            if (bytes > most) throw tooLarge()
            writing { to?.write(buffer, 0, read) }
        }
    }

    /** Tells a full phone apart from a document that cannot be read. */
    private fun <T> writing(work: () -> T): T = try {
        work()
    } catch (e: IOException) {
        throw CodedException(if (isFull(e)) "STORAGE_FULL" else "IO")
    }

    /** A file address could make the app read or overwrite its own private files. */
    private fun requireContent(address: Uri) {
        if (address.scheme != ContentResolver.SCHEME_CONTENT) throw IOException("address")
    }

    private fun isFull(error: Exception) = generateSequence<Throwable>(error) { it.cause }
        .filterIsInstance<ErrnoException>()
        .any { it.errno == OsConstants.ENOSPC || it.errno == OsConstants.EDQUOT }

    private fun unreadable() = CodedException("UNREADABLE_FILE")

    private fun tooLarge() = CodedException("TOO_LARGE")

    private companion object {
        const val BUFFER = 64 * 1024

        /** So that somebody who opens the file sees them first. */
        val FIRST = listOf("README.txt", "manifest.json")
    }
}
