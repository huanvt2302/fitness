# 0003: Supabase behind the Rust API

**Status**: changed on 2026-12-25. The first version proposed Supabase for identity, PostgreSQL and storage. The owner then chose their own server and sign-in with Google only. Photo storage is still open (D5).

**Context**: The specification proposes Supabase Auth and asks for low cost and no custom authentication. It also suggests MinIO for local storage, but the MinIO repository on GitHub is now archived.

**Decision**

- Identity: a self-run copy of Supabase Auth, version 2.189.0. It checks Google's identity token and issues sessions. The phone contacts it only for sessions.
- Data: PostgreSQL on the owner's server. All other requests go through the Rust API, which verifies tokens with public keys. The API contacts the sign-in service only for those keys and to erase a user.
- Pictures: any private storage that speaks the S3 protocol. Cloudflare R2 is proposed, because the domain already uses Cloudflare.
- Development: `services/dev` runs the same sign-in service with a stand-in for Google, and an older MinIO image for storage. Neither MinIO nor the stand-in is for production.

**Alternatives**: Hosted Supabase needs less care, but free projects pause after a week of low activity. Direct client access with Row Level Security would put authorization outside Rust. Checking Google's token in the API itself would need our own sessions, and other sign-in methods could not be added without changing it.

**Confirmed by**: tests of sign-in, renewal, sign-out and erasure against the real service with the stand-in. Google itself, and any storage other than MinIO, have not been tested.

**Consequences**: No email service is needed. Phones without Google Play services cannot sign in. The owner must update the service and keep the settings in [PRODUCTION_SERVER.md](../PRODUCTION_SERVER.md#sign-in-service), because by default it keeps email addresses after a deletion.
