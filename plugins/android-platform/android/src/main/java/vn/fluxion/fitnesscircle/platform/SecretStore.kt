package vn.fluxion.fitnesscircle.platform

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Encrypts small secrets with a key that never leaves the Android Keystore. */
internal class SecretStore(context: Context) {
    private val dir = File(context.noBackupFilesDir, "secrets")

    @Synchronized
    fun store(name: String, value: String) {
        val cipher = Cipher.getInstance(ALGORITHM).apply {
            init(Cipher.ENCRYPT_MODE, key())
            updateAAD(name.toByteArray())
        }
        val sealed = cipher.iv + cipher.doFinal(value.toByteArray())
        dir.mkdirs()
        val file = AtomicFile(fileFor(name))
        val out = file.startWrite()
        try {
            out.write(sealed)
            file.finishWrite(out)
        } catch (e: java.io.IOException) {
            file.failWrite(out)
            throw e
        }
    }

    /** Null when missing, or when the key was lost: the user then signs in again. */
    @Synchronized
    fun load(name: String): String? {
        val file = fileFor(name)
        if (!file.exists()) return null
        val sealed = AtomicFile(file).readFully()
        return try {
            val cipher = Cipher.getInstance(ALGORITHM).apply {
                init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, sealed, 0, IV_BYTES))
                updateAAD(name.toByteArray())
            }
            String(cipher.doFinal(sealed, IV_BYTES, sealed.size - IV_BYTES))
        } catch (_: GeneralSecurityException) {
            file.delete()
            null
        } catch (_: IllegalArgumentException) {
            file.delete()
            null
        }
    }

    @Synchronized
    fun delete(name: String) {
        AtomicFile(fileFor(name)).delete()
    }

    private fun fileFor(name: String): File {
        require(name.matches(Regex("[a-z0-9_-]{1,64}"))) { "invalid name" }
        return File(dir, name)
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(spec) }
            .generateKey()
    }

    private companion object {
        const val ALGORITHM = "AES/GCM/NoPadding"
        const val ALIAS = "fitnesscircle.secrets.v1"
        const val IV_BYTES = 12
    }
}
