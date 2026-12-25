# Restore rehearsal

Four parts. A and C can be done here with invented data. B and D are the owner's. **Nothing here has been run yet.** Results go into `validation.md` with date, commit and numbers.

A rehearsal is good only if the comparison at its end is good, not if no error appeared.

## A. Phone, on the emulator

1. Emulator `fitness_api37`, optimized build, services from `services/dev`, an invented account.
2. Load the invented history: one record of every kind and one run with a gap. Note the numbers of "Your data", the totals of the week and month, the streak, the best lifts, and the drawing of the run.
3. Save a file with the social part. Pull it with `adb pull` and unpack it on the Mac. The CSV files open in a spreadsheet, and the GPX file is valid (`xmllint --noout`).
4. Airplane mode. "Delete all fitness records". Every list is empty.
5. Restore the file. All numbers of step 2 are the same.
6. Save again and compare both `fitness/data.json`. They must be equal.
7. Restore the file a second time: nothing to add.
8. Wipe the emulator, sign in again, restore. Again the numbers of step 2. Then connect Health Connect with one unrelated session: the numbers grow by that one only.
9. Stop the app with `adb shell am kill` or `force-stop` during step 5 of a large file, three times at different moments. Afterwards either nothing or everything is there.
10. Repeat steps 2 to 5 on `fitness_api28`, as far as its WebView allows. If the interface does not start there, write that down; the instrumented tests still cover the dialogs.

## B. Real phone, with the change of key

The steps are in [release-signing.md](release-signing.md#change-of-key-on-the-test-phone). Note the time it takes, the size of the file and every text that was not clear.

Good when: numbers are equal, one real run looks the same, the next reminder comes, and an import from Health Connect counts nothing twice.

## C. Server, on this Mac

Uses `services/dev` with its own database, sign-in service and photo storage. It never touches the real server. Two folders: "old" and "new".

1. Start the services. Make 4 invented accounts A, B, C, D through the app or the test tools: A and B are friends, B is a close friend of A, C blocked D. Every account has posts with pictures of each audience, and there are comments and an open report.
2. Backup like on the server: `pg_dump` of both schemas and a `tar` of the photo folder.
3. After the backup: D deletes the account; A deletes one post and all content is deleted by C; A removes B as friend; B narrows a post to "only me"; one post is removed by the operator. Wait until the jobs have run.
4. Copy the deletion log. Delete the database and photos of the services.
5. Restore as in [PRODUCTION_SERVER.md](../../docs/PRODUCTION_SERVER.md#restore-a-backup): database, photos, `migrate`, `reapply-deletions`. **Before starting the API**, apply the choice of D13. With the recommended one:

```sql
UPDATE posts SET visibility = 'ONLY_ME', privacy_revision = privacy_revision + 1, updated_at = now()
WHERE visibility <> 'ONLY_ME';
UPDATE profiles SET default_visibility = 'ONLY_ME', privacy_revision = privacy_revision + 1, updated_at = now()
WHERE default_visibility <> 'ONLY_ME';
```

   From Phase 6 on, also run the statements in its design under [Clearing up](../phase-6-design.md#clearing-up).

6. Start the API and look with each account.

| Good when | |
|---|---|
| D | Is nowhere, and signing in makes a new empty profile |
| C | Has no post, comment or reaction from before the deletion |
| A | The deleted post is not there. Others see no post of A |
| Pictures | Each remaining post shows its picture. The daily archive has no file attributes such as the type of content, so look closely here |
| B | B is A's friend again. This is the known loss of D13. The narrowed post is "only me" |
| Operator | The removed post stays removed, and the open report is in the list |
| Tokens | Phones that were signed in before go on or ask for a new sign-in, without losing records |

7. Note how long steps 4 to 6 took. This is the time that the service would be away.

If pictures are missing or have the wrong type, the daily archive is not a backup. Then write down what is missing, and change the archive before the beta.

## D. Real server

Only with the owner's approval and never over the live database. Restore the newest backup into a **second, temporary** database without public addresses, count accounts, posts and pictures, compare them with the live numbers, and delete the copy at once, because it holds private data. No one looks at posts. Also try to read the copy that lies at the other place.

Repeat C after every change of the database, and D every six months while people use the service.
