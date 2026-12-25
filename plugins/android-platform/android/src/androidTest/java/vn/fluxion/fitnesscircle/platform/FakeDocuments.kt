package vn.fluxion.fitnesscircle.platform

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import java.io.File
import java.io.FileNotFoundException

/** Holds one document. */
class FakeDocuments : ContentProvider() {
    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (failing) throw FileNotFoundException("secret-name.zip")
        val file = document(checkNotNull(context).cacheDir)
        if (mode == "r" && cut) file.writeBytes(file.readBytes().let { it.copyOf(it.size / 2) })
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.parseMode(mode))
    }

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
        if (method == "android:deleteDocument") deleted++
        return Bundle()
    }

    override fun onCreate() = true

    override fun getType(uri: Uri) = "application/zip"

    override fun query(uri: Uri, p: Array<String>?, s: String?, a: Array<String>?, o: String?) = null

    override fun insert(uri: Uri, values: ContentValues?) = null

    override fun delete(uri: Uri, selection: String?, arguments: Array<String>?) = 0

    override fun update(uri: Uri, values: ContentValues?, selection: String?, arguments: Array<String>?) = 0

    companion object {
        val ADDRESS: Uri =
            Uri.parse("content://vn.fluxion.fitnesscircle.platform.test.documents/document/secret-name.zip")

        @Volatile var failing = false

        /** The place says that all was written, and loses half of it. */
        @Volatile var cut = false
        @Volatile var deleted = 0

        fun document(folder: File) = File(folder, "test-document.zip")
    }
}
