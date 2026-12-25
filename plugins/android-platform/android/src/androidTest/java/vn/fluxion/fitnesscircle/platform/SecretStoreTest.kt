package vn.fluxion.fitnesscircle.platform

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.Key
import java.security.UnrecoverableKeyException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class SecretStoreTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val file = File(context.noBackupFilesDir, "secrets/test")
    private var now = 100_000L

    @After
    fun clean() {
        blocker.deleteRecursively()
        SecretStore(context).delete("test")
        SecretStore(context).delete("other")
        // Some tests damage the key.
        keys().forEach(SecretStore.keystore()::deleteEntry)
    }

    private fun keys() = SecretStore.keystore().aliases().toList().filter { it.startsWith("fitnesscircle.secrets.") }

    /** A folder where Android wants to create the new file. */
    private val blocker = File(file.path + ".new")

    private fun <T> withoutWriting(work: () -> T): T {
        assertTrue(File(blocker, "x").mkdirs())
        return try {
            work()
        } finally {
            blocker.deleteRecursively()
        }
    }

    /** A key that Android keeps but refuses for this use, like a damaged one. */
    private fun damageKey(alias: String = SecretStore.ALIAS) {
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN).build()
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
    fun oneAnswerThatThereIsNoKeyIsRepeated() {
        SecretStore(context).store("test", "synthetic-value")
        var calls = 0
        val shaky = SecretStore(context) { if (calls++ == 0) null else SecretStore.keystore().getKey(it, null) }
        assertEquals("synthetic-value", shaky.load("test"))
    }

    /** The probe key works all the time. */
    @Test
    fun aShortFaultOfTheKeyDoesNotLoseTheSecret() {
        for (fault in listOf<() -> Key?>({ throw UnrecoverableKeyException("invented") }, { null })) {
            SecretStore(context).store("test", "synthetic-value")
            var failing = true
            val shaky = store { if (failing && it == SecretStore.ALIAS) fault() else storedKey(it) }
            // The app asks again with every command, so many loads can happen within a short fault.
            repeat(20) { assertThrows(GeneralSecurityException::class.java) { shaky.load("test") } }
            now += SecretStore.PAUSE_MS
            assertThrows(GeneralSecurityException::class.java) { shaky.load("test") }
            failing = false
            assertEquals("synthetic-value", shaky.load("test"))

            // The earlier failures no longer count.
            failing = true
            repeat(2) {
                now += SecretStore.PAUSE_MS
                assertThrows(GeneralSecurityException::class.java) { shaky.load("test") }
            }
            failing = false
            assertEquals("synthetic-value", shaky.load("test"))
        }
    }

    @Test
    fun aLostKeyGivesNullAfterRepeatedProofAndIsReplaced() {
        SecretStore(context).store("test", "synthetic-value")
        SecretStore.keystore().deleteEntry(SecretStore.ALIAS)
        assertLostAfterRepeatedProof()
        assertFalse(SecretStore.keystore().containsAlias(SecretStore.ALIAS))
        SecretStore(context).store("test", "second")
        assertEquals("second", SecretStore(context).load("test"))
    }

    @Test
    fun aDamagedKeyGivesNullAfterRepeatedProofAndIsReplaced() {
        SecretStore(context).store("test", "synthetic-value")
        damageKey()
        assertLostAfterRepeatedProof()
        SecretStore(context).store("test", "second")
        assertEquals("second", SecretStore(context).load("test"))
    }

    @Test
    fun aRestartOfThePhoneCountsAsAPause() {
        SecretStore(context).store("test", "synthetic-value")
        damageKey()
        now = 90_000
        assertThrows(GeneralSecurityException::class.java) { store().load("test") }
        now = 20_000
        assertThrows(GeneralSecurityException::class.java) { store().load("test") }
        now = 10_000
        assertNull(store().load("test"))
    }

    @Test
    fun aNewSecretBeginsWithoutProofAgainstIt() {
        SecretStore(context).store("test", "synthetic-value")
        damageKey()
        repeat(2) {
            assertThrows(GeneralSecurityException::class.java) { store().load("test") }
            now += SecretStore.PAUSE_MS
        }
        SecretStore(context).store("test", "second")
        damageKey(keys().single())
        assertThrows(GeneralSecurityException::class.java) { store().load("test") }
    }

    private val faults = listOf<() -> Key?>({ throw UnrecoverableKeyException("invented") }, { null })

    @Test
    fun aFaultAndAFailedWriteWhileSavingKeepTheOldSecret() {
        for (fault in faults) {
            SecretStore(context).store("test", "synthetic-value")
            val alias = keys().single()
            val shaky = store { if (it == alias) fault() else storedKey(it) }
            assertThrows(IOException::class.java) { withoutWriting { shaky.store("test", "second") } }
            assertEquals("synthetic-value", SecretStore(context).load("test"))

            // The key that was made for nothing goes with the next secret.
            SecretStore(context).store("test", "third")
            assertEquals("third", SecretStore(context).load("test"))
            assertEquals(1, keys().size)
        }
    }

    @Test
    fun aFaultWhileSavingKeepsTheOtherSecrets() {
        for (fault in faults) {
            SecretStore(context).store("test", "synthetic-value")
            SecretStore(context).store("other", "synthetic-other")
            val shaky = store { if (it == SecretStore.ALIAS) fault() else storedKey(it) }
            shaky.store("test", "second")
            assertEquals("second", SecretStore(context).load("test"))
            assertEquals("synthetic-other", SecretStore(context).load("other"))
        }
    }

    /** The app stopped after it wrote the file with a new key and before it removed the old key. */
    @Test
    fun anOldKeyIsRemovedLater() {
        SecretStore(context).store("test", "synthetic-value")
        store { if (it == SecretStore.ALIAS) null else storedKey(it) }.store("test", "second")
        assertFalse(SecretStore.keystore().containsAlias(SecretStore.ALIAS))
        damageKey()
        assertEquals("second", SecretStore(context).load("test"))
        SecretStore(context).store("test", "third")
        assertFalse(SecretStore.keystore().containsAlias(SecretStore.ALIAS))
        assertEquals("third", SecretStore(context).load("test"))
    }

    /** While Android 9 and 10 write, the old secret is in a .bak file and the other file may be incomplete. */
    @Test
    fun aStopWhileAndroid9WritesKeepsTheOldSecret() {
        val backup = File(file.path + ".bak")
        for (incomplete in listOf(null, byteArrayOf(1, 2, 3))) {
            SecretStore(context).store("test", "synthetic-value")
            assertTrue(file.renameTo(backup))
            incomplete?.let(file::writeBytes)
            // Saving another secret meanwhile keeps the key.
            store { if (it == SecretStore.ALIAS) null else storedKey(it) }.store("other", "synthetic-other")
            assertEquals("synthetic-value", SecretStore(context).load("test"))
            assertFalse(backup.exists())
        }
    }

    /** The first files did not name their key. */
    @Test
    fun aFileOfAnEarlierVersionIsRead() {
        SecretStore(context).store("test", "synthetic-value")
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, storedKey(SecretStore.ALIAS))
        cipher.updateAAD("test".toByteArray())
        file.writeBytes(cipher.iv + cipher.doFinal("synthetic-old".toByteArray()))
        assertEquals("synthetic-old", SecretStore(context).load("test"))
        SecretStore(context).store("test", "second")
        assertEquals("second", SecretStore(context).load("test"))
    }

    @Test
    fun aKeyThatCannotBeReadIsReplaced() {
        SecretStore(context).store("test", "synthetic-value")
        val damaged = SecretStore.keystore().getCreationDate(SecretStore.ALIAS)
        val store = store {
            if (it == SecretStore.ALIAS && SecretStore.keystore().getCreationDate(it) == damaged) {
                throw UnrecoverableKeyException("invented")
            }
            storedKey(it)
        }
        Thread.sleep(1_100) // The new key needs another creation time.
        assertLostAfterRepeatedProof { store }
        store.store("test", "second")
        assertEquals("second", store.load("test"))
    }

    /** Every load uses a new instance, as after the app was closed. */
    private fun assertLostAfterRepeatedProof(open: () -> SecretStore = { store() }) {
        repeat(2) {
            assertThrows(GeneralSecurityException::class.java) { open().load("test") }
            assertTrue(file.exists())
            now += SecretStore.PAUSE_MS
        }
        assertNull(open().load("test"))
        assertFalse(file.exists())
        assertNull(open().load("test"))
    }

    private fun store(readKey: (String) -> Key? = ::storedKey) = SecretStore(context, { now }, readKey)

    private fun storedKey(alias: String): Key? = SecretStore.keystore().getKey(alias, null)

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
