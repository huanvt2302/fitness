package vn.fluxion.fitnesscircle.platform;

import android.util.Base64;
import androidx.credentials.Credential;
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential;

/** Java for the same reason as {@link GoogleIdTokens}. */
final class SyntheticGoogleAnswer {
    /** Has the shape of an identity token, which the library checks. The signature is invented. */
    static final String TOKEN = part("{\"alg\":\"none\"}") + "." + part("{\"sub\":\"1\"}") + ".c3ludGhldGlj";

    private SyntheticGoogleAnswer() {}

    private static String part(String json) {
        return Base64.encodeToString(json.getBytes(), Base64.URL_SAFE | Base64.NO_PADDING | Base64.NO_WRAP);
    }

    static Credential credential() {
        return new GoogleIdTokenCredential.Builder().setId("person@example.test").setIdToken(TOKEN).build();
    }
}
