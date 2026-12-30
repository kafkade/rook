# Dependency licensing

rook's original source is [AGPL-3.0-only](../LICENSE) (MIT before 2026-12-26).
Dependencies keep their own licenses; the project's license does not relicense
them. Content that came from elsewhere is listed in
[THIRD_PARTY.md](../THIRD_PARTY.md).

`cargo deny check` evaluates the complete resolved Rust graph, including
binding-generation tools, against explicit SPDX allowances, each of which must
allow combining with AGPL-3.0. UniFFI's eight
existing MPL-2.0 packages have named exceptions, not a general allowance for
arbitrary new copyleft dependencies. Local path dependencies are allowed
without publishable version constraints because this workspace is unpublished.

## Important embedded and generated components

| Component | Resolved version | License / origin |
| --- | --- | --- |
| UniFFI | 0.33.0 | MPL-2.0; [upstream source](https://github.com/mozilla/uniffi-rs/tree/v0.33.0) |
| kafkade-crypt / kafkade-store | 0.3.0, from the `v0.3.0` Git tag | AGPL-3.0-only; [kafkade-core](https://github.com/kafkade/kafkade-core) |
| KafkadeKit: KafkadeKeychain, KafkadeProtection | 0.3.0 (Swift package, exact version; `Package.resolved` is committed) | AGPL-3.0-only; [kafkade-core](https://github.com/kafkade/kafkade-core) |
| kafkade-testkit | 0.3.0, from the `v0.3.0` Git tag, rook-db's tests only; never shipped | AGPL-3.0-only; [kafkade-core](https://github.com/kafkade/kafkade-core) |
| rusqlite / libsqlite3-sys | 0.44.0 / 0.41.0 | MIT wrappers; bundled database source has its own license |
| SQLCipher | 4.21.0, source shipped by sqlcipher-src | BSD-3-Clause, Zetetic; [upstream](https://github.com/sqlcipher/sqlcipher) |
| foldhash | 0.2.0 | Zlib, through rusqlite's default features, which kafkade-store uses |
| age | 0.13.0 | MIT/Apache-2.0; [upstream](https://github.com/str4d/rage) |

The SQLCipher license was checked in the bundled source, rather than inferred
from the MIT license of its Rust wrapper. These licenses permit combination with
rook's AGPL-3.0-only source, subject to each dependency's obligations. On Apple
platforms SQLCipher uses Apple's CommonCrypto and the app bundles no OpenSSL
([ADR 0017](adr/0017-adopt-shared-kafkade-vault-format.md), spec 008).
`openssl-src` (300.6.1+3.6.3, OpenSSL 3.6.3, Apache-2.0) is built only for
non-Apple targets, so the Rust tests run on Linux CI; it never ships. MPL-2.0 is file-level: do not relabel UniFFI
source or modifications to MPL-covered files as AGPL-3.0-only. UniFFI's MPL-2.0
files carry no "Incompatible With Secondary Licenses" notice; check that again for
any new or upgraded MPL-2.0 crate.

No vendor source or compiled Rust/Swift libraries is included in the initial
Git source inventory; Cargo fetches the pinned dependency versions.
Generated bindings are reproducible and ignored, not manually patched. Swift
packages resolve through Xcode; the committed
`apple/Rook.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved`
pins KafkadeKit's version and revision, and `scripts/ci-policy.py` allows only
that resolution file inside the generated project. KafkadeKit's
`KafkadeTestSupport` product is never linked into the app.

**Before distributing an app binary**, assemble and ship complete applicable
copyright, license, attribution, and source-availability notices for all
included dependencies, including SQLCipher, kafkade-core, and UniFFI. This document
is not a complete binary-distribution notices bundle or legal certification.
Maintain generated-code notices, review any MPL-covered modifications, and
make the corresponding upstream/versioned source available as required.

Build-only lint tools are not components shipped inside the iPhone app.
Documentation tooling is locked separately in `package-lock.json`; Rust
license/advisory checks do not assess those npm packages.

## Updates

Change dependencies through reviewed PRs with `Cargo.lock` updated. Run
`cargo deny check`, the declared Rust-minimum check, and native binding tests.
Do not copy another repository's ignored advisories or loosen license policy
just to make a failing check pass. Document a justified exception and its scope
before accepting one.
