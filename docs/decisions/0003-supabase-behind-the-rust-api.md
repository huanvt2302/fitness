# 0003: Supabase behind the Rust API

**Status**: proposed, partly replaced on 2026-12-25. The owner chose their own server for production, so the API and PostgreSQL run there instead of on Supabase. Supabase Auth remains the proposal for sign-in. Photo storage is open, with Cloudflare R2 proposed because the domain already uses Cloudflare.

**Context**: The specification proposes Supabase Auth and asks for low cost and no custom authentication. It also suggests MinIO for local storage, but the MinIO repository on GitHub is now archived.

**Decision**: Use Supabase for identity, PostgreSQL and private storage. The phone contacts Supabase only to sign in. All other data goes through the Rust API, which verifies tokens with public keys. For development, use the local Supabase stack, which includes storage, instead of MinIO.

**Alternatives**: Direct client access with Row Level Security would put authorization outside Rust. Separate providers for each part add setup work.

**Consequences**: Storage is accessed through the S3 protocol to keep a change of provider possible. Free projects pause after a week of low activity, so a beta probably needs a paid plan. Verification emails need a custom mail provider beyond light testing.
