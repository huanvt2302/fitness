# Release signing

For the owner. **The owner makes, keeps and types the keys and passwords. Nobody else sees them**: not in the repository, not in a chat, not in CI, not in an assistant's session. Nothing here has been run yet.

## Which keys

| Key | Purpose | If lost |
|---|---|---|
| **App signing key** | Android accepts an update only with the same key | Without Google Play: nobody can update any more. Everyone must save a file, remove the app, install it again and restore |
| **Upload key** | Proves to Google that an upload comes from the owner | Google can replace it on request |

**Recommendation**: make an own app signing key and hand it to Google when the app is created there, instead of letting Google make one. Reason: a version given directly to a tester and the version from Google Play then have the same key, so the change to Google Play is an ordinary update, and nobody's records are lost. Google allows this until the first open test or production release ([source](https://support.google.com/googleplay/android-developer/answer/9842756)). The price is that the owner must keep this key safe. If nobody but the owner ever gets a version outside Google Play, Google's own key is the simpler choice.

## Make the keys, once

On the owner's Mac, in the owner's own terminal window. Each command asks for a password; choose a different long one for each and save them in the password manager.

```bash
mkdir -p ~/fitnesscircle-keys && chmod 700 ~/fitnesscircle-keys
keytool -genkeypair -keystore ~/fitnesscircle-keys/app.p12 -storetype PKCS12 \
  -alias fitnesscircle -keyalg RSA -keysize 4096 -validity 10950
keytool -genkeypair -keystore ~/fitnesscircle-keys/upload.p12 -storetype PKCS12 \
  -alias upload -keyalg RSA -keysize 4096 -validity 10950
```

The name that `keytool` asks for becomes visible to everyone who has the app. "FitnessCircle" is enough.

**Keep**: two copies of `app.p12` on two USB sticks in two places, never in the repository or a synchronized folder. The password is kept apart from them. Once a year, check that each copy opens with `keytool -list -keystore <file>`. Write down the SHA-256 fingerprint; it is public.

## Tell Google Cloud, before anyone installs it

Google sign-in works only if the Google Cloud project has an Android client with the package `vn.fluxion.fitnesscircle` and the **SHA-1** fingerprint of the key with which the installed app is signed. Today only the debug key of the development Mac can be known there. Add a client for the new key:

```bash
keytool -list -v -keystore ~/fitnesscircle-keys/app.p12 -alias fitnesscircle | grep SHA1
```

If Google makes the app signing key, take the fingerprint from its page in the Play Console instead. Forgetting this step shows itself as "Google sign-in is not available".

## Make a release

1. All checks of `scripts/check-all.sh` are good, and the working copy has no open changes. Note the commit.
2. Raise `version` in `tauri.conf.json`. The version code follows: 0.5.0 gives 5000. It must always rise.
3. In the owner's terminal. The passwords are typed, not written into a file or the command history:

```bash
export FITNESS_API_URL=… FITNESS_AUTH_URL=… FITNESS_GOOGLE_CLIENT_ID=…
export FITNESS_LAST_VERSION_CODE=…
export FITNESS_KEYSTORE=~/fitnesscircle-keys/app.p12 FITNESS_KEY_ALIAS=fitnesscircle
read -rs FITNESS_KEYSTORE_PASSWORD && export FITNESS_KEYSTORE_PASSWORD
scripts/build-android.sh            # APK for direct installation
```

For Google Play the same with `upload.p12`, the alias `upload`, and `FITNESS_POLICY_URL` with the public address of the policy, and `scripts/build-android.sh --bundle`.

4. The script stops if a check of the design's security pass fails. Do not go around it.
5. `apksigner verify --print-certs <apk>` shows the fingerprint that was written down.
6. Install it as an update on a phone with the version before. Records, sign-in and reminders are still there.
7. Close the terminal window. Keep the APK, the commit and the fingerprint of the file (`shasum -a 256`).

## Change of key on the test phone

The version on the OPPO is signed with the debug key. Android refuses an update with another key, and removing the app deletes all records. So:

1. Install the last version with the **debug key** that contains Phase 5.
2. "Your data", "Save a file", with the social part. Copy the file to the Mac and open the ZIP there.
3. Only then remove the app.
4. Install the version with the release key and sign in.
5. "Restore from a file". Compare numbers and one run with what was noted before.
6. Connect Health Connect again, allow location and notifications again.

This is part B of the [rehearsal](restore-rehearsal.md). If step 2 fails, stop: nothing has been lost yet.

## If something goes wrong

| Event | What to do |
|---|---|
| App signing key lost | Use the second copy. If none is left and Google Play has the key, updates through Google Play go on |
| Upload key lost or seen by others | Make a new one and ask in the Play Console for a reset |
| App signing key seen by others | Stop publishing. Ask Google for a change of key. Tell testers not to install anything from elsewhere |
| A bad release | Android does not go back to a lower version code. Publish the earlier code with a higher number. A migration of the database is not undone, so the earlier code must be able to open it, or the repair goes forward |
