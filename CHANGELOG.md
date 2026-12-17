# Change log

Changes to approved requirements and architecture are recorded here with the original requirement, proposed change, and reason. Routine implementation details do not need an entry.

## 2026-12-17 — Phase 00 baseline

- Requirement: Establish project documentation and architecture before implementation.
- Change: Added the Phase 00 architecture, repository structure, dependency rationale, and gated implementation plan based on the supplied Technical Implementation Specification v1.0.
- Reason: The repository was empty and the specification requires review and approval of Phase 00 before Phase 01 begins.
- Architecture deviations: None proposed.

## 2026-12-17 — Phase 01 application foundation

- Requirement: Establish a Tauri 2, TypeScript/React, Rust, SQLite/SQLx application that initializes offline and provides a restricted desktop shell.
- Change: Added npm/Vite/Tailwind frontend, Tauri 2 configuration and core-only capability, shared Rust library, typed app/settings commands, tracing diagnostics, SQLx SQLite pool, embedded initial settings migration, and frontend/Rust tests. Preserved the Phase 00 architecture and added the actual implementation record to its documents.
- Reason: Implement the user-approved Phase 01 scope on `feature/phase-01-foundation`.
- Architecture deviations: None. Configuration is currently represented by local database settings and startup defaults; no credentials or network configuration were added.
- Verification: `npm ci` completed. Frontend production build passed. Frontend navigation test initially exposed an assertion made after leaving the Overview page; moved the database assertion before navigation and reran. Rust test/build and desktop launch results are recorded after completion.
- Dependency review: npm initially reported three Vitest advisories (one moderate, two critical). Upgraded Vitest to 5.1.2; `npm audit` then reported zero vulnerabilities.
- Configuration: Added `THOTH_DATABASE_PATH` as an optional machine-specific override; default remains the per-user Tauri app-data path.
