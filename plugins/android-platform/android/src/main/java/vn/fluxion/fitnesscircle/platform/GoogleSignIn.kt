package vn.fluxion.fitnesscircle.platform

import android.app.Activity
import androidx.credentials.ClearCredentialStateRequest
import androidx.credentials.CredentialManager
import androidx.credentials.GetCredentialRequest
import androidx.credentials.exceptions.ClearCredentialException
import androidx.credentials.exceptions.ClearCredentialProviderConfigurationException
import androidx.credentials.exceptions.ClearCredentialUnsupportedException
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.GetCredentialInterruptedException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import androidx.credentials.exceptions.GetCredentialUnsupportedException
import androidx.credentials.exceptions.NoCredentialException

/** Asks Google for an identity token. The token goes to Rust only and is never logged or stored here. */
internal class GoogleSignIn(private val manager: CredentialManager) {
    /** Null when the person closes Google's sheet. */
    suspend fun idToken(activity: Activity, serverClientId: String, hashedNonce: String): String? {
        val option = GoogleIdTokens.signInOption(serverClientId, hashedNonce)
        val request = GetCredentialRequest.Builder().addCredentialOption(option).build()
        val credential = try {
            manager.getCredential(activity, request).credential
        } catch (_: GetCredentialCancellationException) {
            return null
        } catch (e: GetCredentialException) {
            throw CodedException(codeOf(e))
        }
        return GoogleIdTokens.tokenOf(credential) ?: throw CodedException(FAILED)
    }

    /** Makes Google ask again which account to use. */
    suspend fun clear() {
        try {
            manager.clearCredentialState(ClearCredentialStateRequest())
        } catch (_: ClearCredentialProviderConfigurationException) {
            throw CodedException(UNAVAILABLE)
        } catch (_: ClearCredentialUnsupportedException) {
            throw CodedException(UNAVAILABLE)
        } catch (_: ClearCredentialException) {
            throw CodedException(FAILED)
        }
    }

    private fun codeOf(error: GetCredentialException) = when (error) {
        is NoCredentialException,
        is GetCredentialProviderConfigurationException,
        is GetCredentialUnsupportedException -> UNAVAILABLE
        is GetCredentialInterruptedException -> "INTERRUPTED"
        else -> FAILED
    }

    private companion object {
        const val UNAVAILABLE = "UNAVAILABLE"
        const val FAILED = "GOOGLE_SIGN_IN"
    }
}
