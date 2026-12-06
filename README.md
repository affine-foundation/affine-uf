# Affine User Foundation

Affine's shared kernel interface and native userspace library for systems
including Resilient/OS. The crate contains the capability and object types,
wire records, syscall selectors, IPC and device interfaces, and
s390x userspace operations.

The loader-to-nucleus IPL handoff is published by [Affine IPL](https://github.com/affine-foundation/affine-ipl).

## Using a release

For a host tool or the nucleus, add the shared interface dependency.

```toml
[dependencies]
affine-uf = { git = "https://github.com/affine-foundation/affine-uf", tag = "v0.3.0" }
```

Native userspace applications enable the `userspace` feature, which adds
syscall invocation, ART window access and the native IPC and device helpers.

```toml
[dependencies]
affine-uf = { git = "https://github.com/affine-foundation/affine-uf", tag = "v0.3.0", features = ["userspace"] }
```

Cargo fetches the sources from the tagged Git revision. Commit the application's
`Cargo.lock` and use the SDK release associated with the target nucleus.
The crate release version and the kernel interface version reported by
`machine_info` are distinct.

The consuming project's Cargo configuration selects the target. Native
applications currently use nightly Rust with `rust-src` and the following
`.cargo/config.toml` settings.

```toml
[build]
target = "s390x-unknown-none-softfloat"

[unstable]
build-std = ["core"]
build-std-features = ["compiler-builtins-mem"]
```

## Development

Run the portable interface tests on the development host.

```sh
cargo test --locked
```

Check the complete native interface on the guest target.

```sh
cargo check --locked --features userspace --target s390x-unknown-none-softfloat -Zbuild-std=core -Zbuild-std-features=compiler-builtins-mem
```

Target integration tests live in the Affine kernel repository.
See [Affine's architecture reference](https://affine-foundation.github.io/affine/architecture/)
for the kernel interface contract.

## API documentation

[Affine User Foundation reference](https://affine-foundation.github.io/affine-uf/).

Generate the complete Rust API reference locally.

```sh
cargo doc --locked --no-deps --features userspace --target s390x-unknown-none-softfloat -Zbuild-std=core -Zbuild-std-features=compiler-builtins-mem
```

The output is in `target/s390x-unknown-none-softfloat/doc/affine_uf/`.

## License

Apache 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
