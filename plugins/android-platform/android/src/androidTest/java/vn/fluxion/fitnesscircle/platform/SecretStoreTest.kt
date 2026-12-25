package vn.fluxion.fitnesscircle.platform

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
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
    fun clean() = SecretStore(context).delete("test")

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
