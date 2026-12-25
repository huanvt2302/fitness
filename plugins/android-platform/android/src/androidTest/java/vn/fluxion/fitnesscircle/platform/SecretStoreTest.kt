package vn.fluxion.fitnesscircle.platform

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.security.UnrecoverableKeyException
import javax.crypto.KeyGenerator
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class SecretStoreTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val file = File(context.noBackupFilesDir, "secrets/test")

    @After
    fun clean() {
        SecretStore(context).delete("test")
        // Some tests damage the key.
        SecretStore.keystore().deleteEntry(SecretStore.ALIAS)
    }

    /** A key that Android keeps but refuses for this use, like a damaged one. */
    private fun damageKey() {
        val spec = KeyGenParameterSpec.Builder(SecretStore.ALIAS, KeyProperties.PURPOSE_SIGN).build()
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_HMAC_SHA256, "AndroidKeyStore")
            .apply { init(spec) }
            .generateKey()
    }

    @Test
    fun aFailingKeystoreDoesNotLoseTheSecret() {
        SecretStore(context).store("test", "synthetic-value")
        val broken = SecretStore(context) { throw UnrecoverableKeyException("invented") }
        assertThrows(UnrecoverableKeyException::class.java) { broken.load("test") }
        assertThrows(UnrecoverableKeyException::class.java) { broken.store("test", "second") }
        assertEquals("synthetic-value", SecretStore(context).load("test"))
    }

    @Test
    fun oneFailedCallIsRepeated() {
        SecretStore(context).store("test", "synthetic-value")
        var calls = 0
        val shaky = SecretStore(context) {
            if (calls++ == 0) throw UnrecoverableKeyException("invented")
            SecretStore.keystore().getKey(it, null)
        }
        assertEquals("synthetic-value", shaky.load("test"))
    }

    @Test
    fun aLostKeyGivesNullAndIsReplaced() {
        SecretStore(context).store("test", "synthetic-value")
        SecretStore.keystore().deleteEntry(SecretStore.ALIAS)
        assertNull(SecretStore(context).load("test"))
        assertFalse(SecretStore.keystore().containsAlias(SecretStore.ALIAS))
        SecretStore(context).store("test", "second")
        assertEquals("second", SecretStore(context).load("test"))
    }

    @Test
    fun aDamagedKeyGivesNullAndIsReplaced() {
        SecretStore(context).store("test", "synthetic-value")
        damageKey()
        assertNull(SecretStore(context).load("test"))
        SecretStore(context).store("test", "second")
        assertEquals("second", SecretStore(context).load("test"))
    }

    @Test
    fun aKeyThatCannotBeReadIsReplaced() {
        SecretStore(context).store("test", "synthetic-value")
        val damaged = SecretStore.keystore().getCreationDate(SecretStore.ALIAS)
        val store = SecretStore(context) {
            val keys = SecretStore.keystore()
            if (it == SecretStore.ALIAS && keys.getCreationDate(it) == damaged) {
                throw UnrecoverableKeyException("invented")
            }
            keys.getKey(it, null)
        }
        Thread.sleep(1_100) // The new key needs another creation time.
        assertNull(store.load("test"))
        store.store("test", "second")
        assertEquals("second", store.load("test"))
    }

    @Test
    fun aNewInstanceReadsTheSecret() {
        SecretStore(context).store("test", "synthetic-value")
        assertEquals("synthetic-value", SecretStore(context).load("test"))
        SecretStore(context).store("test", "second")
        assertEquals("second", SecretStore(context).load("test"))
    }

    @Test
    fun theFileIsNotReadable() {
        SecretStore(context).store("test", "synthetic-value")
        assertFalse(String(file.readBytes(), Charsets.ISO_8859_1).contains("synthetic"))
    }

    @Test
    fun aDamagedOrMissingSecretIsNull() {
        val store = SecretStore(context)
        assertNull(store.load("test"))
        for (damage in listOf(byteArrayOf(1, 2, 3), ByteArray(60))) {
            store.store("test", "synthetic-value")
            file.writeBytes(damage)
            assertNull(store.load("test"))
        }
    }

    @Test
    fun aNameCannotLeaveTheFolder() {
        assertThrows(IllegalArgumentException::class.java) { SecretStore(context).store("../x", "v") }
    }
}
