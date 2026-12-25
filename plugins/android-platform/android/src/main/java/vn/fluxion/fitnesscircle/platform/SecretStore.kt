package vn.fluxion.fitnesscircle.platform

import android.content.Context
import android.os.SystemClock
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.system.Os
import android.system.OsConstants
import android.util.AtomicFile
import android.util.Log
import java.io.File
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.InvalidKeyException
import java.security.Key
import java.security.KeyStore
import java.security.ProviderException
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Encrypts small secrets with a key that never leaves the Android Keystore. */
internal class SecretStore(
    context: Context,
    /** Milliseconds since the phone started. */
    private val now: () -> Long = SystemClock::elapsedRealtime,
    /** Null when there is no such key. Tests replace it. */
    private val readKey: (String) -> Key? = { keystore().getKey(it, null) },
) {
    private val dir = File(context.noBackupFilesDir, "secrets")

    /**
     * When the key fails, a new one is used under another name. The old key goes only after no file needs it, so a
     * failure or a stop at any step leaves either the old secret or the new one.
     */
    fun store(name: String, value: String) = synchronized(LOCK) {
        val target = fileFor(name)
        dir.mkdirs()
        val alias = if (exists(name)) aliasIn(AtomicFile(target).readFully()) else ALIAS
        val sealed = try {
            withKey(alias) { key -> key?.let { seal(it, alias, name, value) } }
        } catch (_: DamagedKeyException) {
            null
        } ?: unusedAlias().let { seal(newKey(it), it, name, value) }
        // First, so that they never count against the new secret.
        failuresOf(name).delete()
        val file = AtomicFile(target)
        val out = file.startWrite()
        try {
            out.write(sealed)
        } catch (e: IOException) {
            file.failWrite(out)
            throw e
        }
        file.finishWrite(out)
        // Android only logs it when the last step fails.
        if (!file.readFully().contentEquals(sealed)) throw IOException("the secret was not saved")
        removeUnusedKeys()
    }

    /**
     * Null when missing, or when the secret or its key is certainly lost: the user then signs in again. Any other
     * failure is thrown and changes nothing, because the Keystore can fail for a moment.
     */
    fun load(name: String): String? = synchronized(LOCK) {
        val file = fileFor(name)
        if (!exists(name)) return null
        val sealed = AtomicFile(file).readFully()
        val alias = aliasIn(sealed)
        val value = try {
            withKey(alias) { key -> open(key ?: throw InvalidKeyException("no key"), name, sealed) }
        } catch (_: AEADBadTagException) {
            null
        } catch (e: DamagedKeyException) {
            if (!isProven(name)) throw e
            null
        }
        if (value == null) delete(name) else failuresOf(name).delete()
        return value
    }

    fun delete(name: String): Unit = synchronized(LOCK) {
        AtomicFile(fileFor(name)).delete()
        failuresOf(name).delete()
    }

    /** Android 9 and 10 keep the old file under another name while they write. [AtomicFile] brings it back. */
    private fun exists(name: String) = fileFor(name).exists() || File(dir, name + BACKUP).exists()

    /** A file begins with the name of its key and a line break. The first files did not. */
    private fun headerOf(sealed: ByteArray) =
        HEADER.find(String(sealed, 0, minOf(sealed.size, MAX_HEADER_BYTES), Charsets.ISO_8859_1))?.value.orEmpty()

    private fun aliasIn(sealed: ByteArray) = headerOf(sealed).trimEnd().ifEmpty { ALIAS }

    /** The keys that the files need. Fails when one cannot be read, because its key must not be lost. */
    private fun usedAliases(): Set<String> {
        val files = dir.listFiles() ?: throw IOException("the secrets cannot be listed")
        return files.map { it.name.removeSuffix(BACKUP) }.filter(NAME::matches).toSet()
            .mapTo(HashSet()) { aliasIn(AtomicFile(File(dir, it)).readFully()) }
    }

    private fun unusedAlias(): String {
        val used = usedAliases()
        return generateSequence(1) { it + 1 }.map { "$ALIASES$it" }.first { it !in used }
    }

    /** Also removes what an earlier stop left. The secret is saved already, so a failure can wait for the next one. */
    private fun removeUnusedKeys() {
        try {
            val keystore = keystore()
            val unused = keystore.aliases().toList().filter { it.startsWith(ALIASES) } - usedAliases()
            if (unused.isEmpty()) return
            // Otherwise the old file could come back after a power failure, without its key.
            val folder = Os.open(dir.path, OsConstants.O_RDONLY, 0)
            try {
                Os.fsync(folder)
            } finally {
                Os.close(folder)
            }
            unused.forEach(keystore::deleteEntry)
        } catch (e: Exception) {
            Log.w(TAG, "old keys were not removed", e)
        }
    }

    /**
     * Counts a load that failed because of the key. Only several of them prove that the key is lost, each a while
     * after the one before and none successful in between. The count is in a file, because the app may be closed
     * between them.
     */
    private fun isProven(name: String): Boolean {
        val file = failuresOf(name)
        val saved = if (file.exists()) file.readText().split(' ').mapNotNull(String::toLongOrNull) else emptyList()
        val (count, last) = saved.takeIf { it.size == 2 } ?: listOf(0L, 0L)
        val now = now()
        // The time begins again at zero when the phone restarts.
        val isSeparate = count == 0L || now < last || now - last >= PAUSE_MS
        if (isSeparate) file.writeText("${count + 1} $now")
        return isSeparate && count + 1 >= PROOF
    }

    /** The dot keeps it apart from the secrets. */
    private fun failuresOf(name: String) = File(dir, "$name.failures")

    private fun fileFor(name: String): File {
        require(NAME.matches(name)) { "invalid name" }
        return File(dir, name)
    }

    private fun seal(key: SecretKey, alias: String, name: String, value: String): ByteArray {
        val cipher = Cipher.getInstance(ALGORITHM).apply {
            init(Cipher.ENCRYPT_MODE, key)
            updateAAD(name.toByteArray())
        }
        return "$alias\n".toByteArray() + cipher.iv + cipher.doFinal(value.toByteArray())
    }

    private fun open(key: SecretKey, name: String, sealed: ByteArray): String {
        val start = headerOf(sealed).length
        if (sealed.size < start + IV_BYTES + TAG_BYTES) throw AEADBadTagException("too short")
        val cipher = Cipher.getInstance(ALGORITHM).apply {
            init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(8 * TAG_BYTES, sealed, start, IV_BYTES))
            updateAAD(name.toByteArray())
        }
        return String(cipher.doFinal(sealed, start + IV_BYTES, sealed.size - start - IV_BYTES))
    }

    /** This key fails although the Keystore works. */
    private class DamagedKeyException(cause: Exception) : GeneralSecurityException(cause)

    /**
     * Android does not say reliably whether a failure will pass. So the key counts as damaged only when it fails
     * twice and a new key works in between. Even that can be a short fault, see [isProven].
     */
    private fun <T> withKey(alias: String, work: (SecretKey?) -> T): T {
        val attempt = { work(readKey(alias) as? SecretKey) }
        return try {
            attempt()
        } catch (first: Exception) {
            if (!isKeyFailure(first) || !keystoreWorks()) throw first
            try {
                attempt()
            } catch (second: Exception) {
                throw if (isKeyFailure(second)) DamagedKeyException(second) else second
            }
        }
    }

    /** A wrong tag means that the file is damaged, not the key. */
    private fun isKeyFailure(error: Exception) =
        (error is GeneralSecurityException && error !is AEADBadTagException) || error is ProviderException

    private fun keystoreWorks(): Boolean = try {
        newKey(PROBE)
        val works = (readKey(PROBE) as? SecretKey)?.let { seal(it, PROBE, PROBE, "") } != null
        keystore().deleteEntry(PROBE)
        works
    } catch (_: GeneralSecurityException) {
        false
    } catch (_: ProviderException) {
        false
    }

    private fun newKey(alias: String): SecretKey {
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(spec) }
            .generateKey()
    }

    internal companion object {
        fun keystore(): KeyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

        private const val ALGORITHM = "AES/GCM/NoPadding"
        private const val ALIASES = "fitnesscircle.secrets.v"
        const val ALIAS = "${ALIASES}1"
        private val HEADER = Regex("^fitnesscircle\\.secrets\\.v[0-9]+\n")
        private const val MAX_HEADER_BYTES = 40
        private val NAME = Regex("[a-z0-9_-]{1,64}")
        private const val BACKUP = ".bak"
        private const val TAG = "SecretStore"

        /** For all instances, because they share the files and the keys. */
        private val LOCK = Any()
        private const val PROBE = "fitnesscircle.probe"
        const val PAUSE_MS = 30_000L
        private const val PROOF = 3
        private const val IV_BYTES = 12
        private const val TAG_BYTES = 16
    }
}
