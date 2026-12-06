# Contributing to Affine

## GitHub workflow

1. Use [GitHub Issues](https://github.com/affine-foundation/affine-uf/issues) for bug reports
   and proposals. For bugs, include the commit, test command, platform, and
   relevant logs. For changes to a kernel interface or architecture rule, open
   an issue to discuss the proposed behavior before starting a large change.
2. Fork the repository and create a topic branch from `master`.
3. Open a [pull request](https://github.com/affine-foundation/affine-uf/pulls) against
   `master`. Explain what changed and why, link any related issue, and list the
   checks you ran. Include the affected ABI or architecture documentation when
   the observable behavior changes.

Follow the [Code of Conduct](CODE_OF_CONDUCT.md). For suspected vulnerabilities,
use the private reporting instructions in the [security policy](SECURITY.md).

## Local checks

Use the Rust toolchain specified in `rust-toolchain.toml`. Choose checks for the
area you changed.

| Change | Local check |
| --- | --- |
| ABI | `cargo test --locked` |
| Userspace library | `cargo check --features userspace --target s390x-unknown-none-softfloat -Zbuild-std=core -Zbuild-std-features=compiler-builtins-mem` |
| Kernel interface behavior | Run the corresponding IPL and userspace suites in Affine using the matching SDK revision |

## Licensing

Code and code examples use [Apache 2.0](LICENSE). Submit material you have
permission to contribute under the license that applies to it and preserve
third-party attribution.
