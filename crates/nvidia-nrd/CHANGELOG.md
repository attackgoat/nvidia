# nvidia-nrd Changelog

## 0.2.0 (Unreleased)

- **Breaking:** Update the optional `vk-graph` adapter from 0.14.7 to 0.15.
- Update NRD to `4.18.0` with NRI `v191`.
- Return native integration failures to the caller instead of triggering NRI's
  default debugger trap. Retire the failed context after GPU completion. The
  `.nrderr` section of linked PE and ELF executables identifies this policy.

Publication is pending the crates.io release of `vk-graph` 0.15 and completion
of the release gates.

## 0.1.1 (2026-09-10)

- Fix repeated native compilation in downstream projects by watching SDK source
  files individually instead of recursively watching the entire SDK directory.

## 0.1.0 (2026-09-05)

Published `nvidia-nrd` to crates.io. Initial extraction from private codebase.

- NRD RELAX SH on x86-64 Linux/Windows and Apple silicon macOS.
- Default-enabled optional `vk-graph` 0.14.7 adapter and graph-independent Vulkan APIs.
- SDK-free documentation builds; no NVIDIA SDK payloads vendored in the crate.

The declared minimum Rust version is 1.95, including default-feature dependencies.
Native SDK components retain their upstream licenses separately from these
MIT OR Apache-2.0 bindings.
