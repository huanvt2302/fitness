package vn.fluxion.fitnesscircle.platform

import android.content.Context
import android.os.SystemClock
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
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

    @Synchronized
    fun store(name: String, value: String) {
        val sealed = try {
            withKey { seal(it ?: newKey(ALIAS), name, value) }
        } catch (_: DamagedKeyException) {
            // Nothing is lost: what this key has encrypted cannot be read any more.
            keystore().deleteEntry(ALIAS)
            seal(newKey(ALIAS), name, value)
        }
        dir.mkdirs()
        val file = AtomicFile(fileFor(name))
        val out = file.startWrite()
        try {
            out.write(sealed)
            file.finishWrite(out)
            failuresOf(name).delete()
        } catch (e: java.io.IOException) {
            file.failWrite(out)
            throw e
        }
    }

    /**
     * Null when missing, or when the secret or its key is certainly lost: the user then signs in again. Any other
     * failure is thrown and changes nothing, because the Keystore can fail for a moment.
     */
    @Synchronized
    fun load(name: String): String? {
        val file = fileFor(name)
        if (!file.exists()) return null
        val sealed = AtomicFile(file).readFully()
        val value = try {
            withKey { key -> open(key ?: throw InvalidKeyException("no key"), name, sealed) }
        } catch (_: AEADBadTagException) {
            null
        } catch (e: DamagedKeyException) {
            if (!isProven(name)) throw e
            null
        }
        if (value == null) delete(name) else failuresOf(name).delete()
        return value
    }

    @Synchronized
    fun delete(name: String) {
        AtomicFile(fileFor(name)).delete()
        failuresOf(name).delete()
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
        require(name.matches(Regex("[a-z0-9_-]{1,64}"))) { "invalid name" }
        return File(dir, name)
    }

    private fun seal(key: SecretKey, name: String, value: String): ByteArray {
        val cipher = Cipher.getInstance(ALGORITHM).apply {
            init(Cipher.ENCRYPT_MODE, key)
            updateAAD(name.toByteArray())
        }
        return cipher.iv + cipher.doFinal(value.toByteArray())
    }

    private fun open(key: SecretKey, name: String, sealed: ByteArray): String {
        if (sealed.size < IV_BYTES + TAG_BYTES) throw AEADBadTagException("too short")
        val cipher = Cipher.getInstance(ALGORITHM).apply {
            init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(8 * TAG_BYTES, sealed, 0, IV_BYTES))
            updateAAD(name.toByteArray())
        }
        return String(cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES))
    }

    /** This key fails although the Keystore works. */
    private class DamagedKeyException(cause: Exception) : GeneralSecurityException(cause)

    /**
     * Android does not say reliably whether a failure will pass. So the key counts as damaged only when it fails
     * twice and a new key works in between. Even that can be a short fault, see [isProven].
     */
    private fun <T> withKey(work: (SecretKey?) -> T): T {
        val attempt = { work(readKey(ALIAS) as? SecretKey) }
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
        val works = (readKey(PROBE) as? SecretKey)?.let { seal(it, PROBE, "") } != null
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
        const val ALIAS = "fitnesscircle.secrets.v1"
        private const val PROBE = "fitnesscircle.probe"
        const val PAUSE_MS = 30_000L
        private const val PROOF = 3
        private const val IV_BYTES = 12
        private const val TAG_BYTES = 16
    }
}
