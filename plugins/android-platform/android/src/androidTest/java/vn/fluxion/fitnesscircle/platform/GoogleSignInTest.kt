package vn.fluxion.fitnesscircle.platform

import android.app.Activity
import android.content.Context
import android.os.Bundle
import androidx.credentials.ClearCredentialStateRequest
import androidx.credentials.Credential
import androidx.credentials.CredentialManager
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetCredentialResponse
import androidx.credentials.PasswordCredential
import androidx.credentials.exceptions.ClearCredentialProviderConfigurationException
import androidx.credentials.exceptions.ClearCredentialUnknownException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialInterruptedException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import androidx.credentials.exceptions.GetCredentialUnknownException
import androidx.credentials.exceptions.GetCredentialUnsupportedException
import androidx.credentials.exceptions.NoCredentialException
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith

/** Google's answers are invented. A real sign-in needs the owner's client ID and a Google account. */
@RunWith(AndroidJUnit4::class)
class GoogleSignInTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    private class FakeManager(real: CredentialManager, private val answer: () -> Credential) :
        CredentialManager by real {
        var asked: GetCredentialRequest? = null

        override suspend fun getCredential(context: Context, request: GetCredentialRequest): GetCredentialResponse {
            asked = request
            return GetCredentialResponse(answer())
        }

        override suspend fun clearCredentialState(request: ClearCredentialStateRequest) {
            answer()
        }
    }

    private fun manager(answer: () -> Credential) = FakeManager(CredentialManager.create(context), answer)

    private fun ask(manager: CredentialManager): String? {
        lateinit var activity: Activity
        InstrumentationRegistry.getInstrumentation().runOnMainSync { activity = Activity() }
        return runBlocking { GoogleSignIn(manager).idToken(activity, "client.example.test", "hash") }
    }

    private fun code(work: () -> Unit) = assertThrows(CodedException::class.java) { work() }.code

    @Test
    fun theTokenIsReturnedAndTheNonceIsSent() {
        val manager = manager { SyntheticGoogleAnswer.credential() }
        assertEquals(SyntheticGoogleAnswer.TOKEN, ask(manager))
        val option = manager.asked?.credentialOptions?.single()?.requestData?.toString().orEmpty()
        assertEquals(true, option.contains("client.example.test") && option.contains("hash"))
    }

    @Test
    fun closingTheSheetGivesNull() = assertNull(ask(manager { throw GetCredentialCancellationException() }))

    @Test
    fun eachFailureHasItsCode() {
        val codes = mapOf(
            NoCredentialException() to "UNAVAILABLE",
            GetCredentialProviderConfigurationException() to "UNAVAILABLE",
            GetCredentialUnsupportedException() to "UNAVAILABLE",
            GetCredentialInterruptedException() to "INTERRUPTED",
            GetCredentialUnknownException("must not be repeated") to "GOOGLE_SIGN_IN",
        )
        for ((failure, expected) in codes) assertEquals(expected, code { ask(manager { throw failure }) })
    }

    @Test
    fun anAnswerWithoutAGoogleTokenIsAFailure() {
        val answers = listOf(
            PasswordCredential("person@example.test", "synthetic"),
            CustomCredential("example.test.OTHER", Bundle()),
            CustomCredential(SyntheticGoogleAnswer.credential().type, Bundle()),
        )
        for (answer in answers) assertEquals("GOOGLE_SIGN_IN", code { ask(manager { answer }) })
    }

    @Test
    fun clearingReportsAMissingProvider() {
        fun clear(answer: () -> Credential) = runBlocking { GoogleSignIn(manager(answer)).clear() }
        clear { SyntheticGoogleAnswer.credential() }
        assertEquals("UNAVAILABLE", code { clear { throw ClearCredentialProviderConfigurationException() } })
        assertEquals("GOOGLE_SIGN_IN", code { clear { throw ClearCredentialUnknownException() } })
    }
}
