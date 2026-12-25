# 0004: Authorize media on every request

**Status**: accepted 2026-12-25 with the Phase 0 plan, confirmed by spike S8

**Decision**: The API checks `can_view_post` and returns a storage link valid for 60 seconds. The Rust core downloads the image.

**Alternatives**: Long-lived links keep working after a friend is removed. Sending every image through the API gives immediate revocation but costs more bandwidth and server time. It remains an option if 60 seconds is judged too long.

**Consequences**: An issued link can be used by anyone holding it until it expires. This limit is documented for users.
