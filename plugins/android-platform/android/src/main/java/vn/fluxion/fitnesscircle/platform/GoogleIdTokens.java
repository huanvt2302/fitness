package vn.fluxion.fitnesscircle.platform;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;
import androidx.credentials.Credential;
import androidx.credentials.CredentialOption;
import androidx.credentials.CustomCredential;
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption;
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential;

/**
 * The only code that touches Google's googleid library. It is Java because googleid 1.2.1 was built with Kotlin
 * 2.4, and the Kotlin 2.2 compiler of the generated Tauri project refuses to read its classes. Move it into
 * GoogleSignIn.kt when that compiler is 2.3 or newer.
 */
final class GoogleIdTokens {
    private GoogleIdTokens() {}

    @NonNull
    static CredentialOption signInOption(@NonNull String serverClientId, @NonNull String hashedNonce) {
        return new GetSignInWithGoogleOption.Builder(serverClientId).setNonce(hashedNonce).build();
    }

    /** Null when Google answered with something other than an identity token. */
    @Nullable
    static String tokenOf(@NonNull Credential credential) {
        if (!(credential instanceof CustomCredential) || !isGoogleType(credential.getType())) return null;
        try {
            return GoogleIdTokenCredential.createFrom(credential.getData()).getIdToken();
        } catch (Exception e) {
            // GoogleIdTokenParsingException, which Kotlin does not declare and Java then refuses to name here.
            return null;
        }
    }

    private static boolean isGoogleType(String type) {
        return type.equals(GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL)
                || type.equals(GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_SIWG_CREDENTIAL);
    }
}
