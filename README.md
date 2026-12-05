# Affine User Foundation

Rust interface crates for Affine and systems built on its kernel, including
Resilient/OS.

- `affine-abi` defines syscall selectors, statuses, capabilities, IPC records,
  device interfaces, IPL handoff and other shared layouts. It supports host
  tooling as well as the kernel and userspace.
- `affine-uf` provides userspace syscall wrappers, IPC helpers, ART window
  accessors and device interfaces for s390x. Its public types use `affine-abi`.

## Using a release

Add the crates required by your application to its Cargo manifest.

```toml
[dependencies]
affine-abi = { git = "https://github.com/assembler-0/affine-uf", tag = "v0.1.0" }
affine-uf = { git = "https://github.com/assembler-0/affine-uf", tag = "v0.1.0" }
```

Cargo fetches the sources from the tagged Git revision. Commit the application's
`Cargo.lock` and use the SDK release associated with the target nucleus.
The crate release version and the kernel interface version reported by
`machine_info` are distinct.

For native userspace development, use nightly Rust with `rust-src` and the
kernel's current target, `s390x-unknown-none-softfloat`. A project's
`.cargo/config.toml` can select it.

```toml
[build]
target = "s390x-unknown-none-softfloat"

[unstable]
build-std = ["core"]
build-std-features = ["compiler-builtins-mem"]
```

## Development

```sh
cargo test -p affine-abi
cd uf
cargo check
```

The ABI crate is the default workspace member so that host tests run with
`cargo test` from the repository root. The userspace crate uses the s390x
target configuration in `uf/.cargo/config.toml` when built from that directory.
Target integration tests live in the Affine kernel repository.

See [Affine's architecture reference](https://assembler-0.github.io/affine/architecture/)
for the kernel interface contract.

## API documentation

[Kernel ABI and userspace library reference](https://assembler-0.github.io/affine-uf/).

Generate both Rust API references locally with
`cd uf && cargo doc --locked --no-deps -p affine-abi -p affine-uf`.
The output is in `target/s390x-unknown-none-softfloat/doc/` at the workspace root.

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
