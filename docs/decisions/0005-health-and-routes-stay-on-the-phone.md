# 0005: Health records and routes stay on the phone

**Status**: accepted 2026-12-25 with the Phase 0 plan, approved with the plan

**Decision**: The API accepts only a limited summary chosen by the user. It has no field for heart rate, steps, source records or coordinates.

**Alternatives**: Encrypted cloud backup would protect against losing a phone, but needs key recovery and a clear explanation. It can be added later without changing this decision.

**Consequences**: History does not move to a new phone by itself. Export reduces the loss. Friends cannot see routes on a map.
