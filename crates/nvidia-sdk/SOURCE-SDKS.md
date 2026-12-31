# Source SDK Requirements

This repository contains bindings, not SDK payloads. Linux and Windows OMM use
the hash-verified official 1.10.0 archives in `sdk-lock.toml`.

> [!WARNING]
> Those OMM archives do not contain `LICENSE.txt`. Redistribution requires
> obtaining the upstream license and reviewing third-party notices separately.

NRD, WaveWorks and macOS OMM are **automatically acquired and assembled** from official
upstream ZIP archives. Every archive, including every dependency, is pinned by
SHA-256 in `sdk-lock.toml`. These hashes were computed from actual downloads, so
tags cannot silently change their contents.

Source dependencies, layout changes, and exact-match patches are included in the
cache identity. Assembly runs under an exclusive lock in a temporary directory.
It is published only after patching and required-file validation succeed.

Incomplete assemblies are not cache hits. No SDK payloads are stored in this
repository. There is no implicit Retro path or vendored-source fallback.

Normal native builds need network access once, then reuse `NVIDIA_SDK_CACHE`
(or the normal user cache). To prefetch explicitly:

```sh
cargo run -p nvidia-sdk -- verify nrd --target x86_64-unknown-linux-gnu
cargo run -p nvidia-sdk -- verify omm --target aarch64-apple-darwin
```

Use CLI `--offline`, `NVIDIA_SDK_OFFLINE=1`, or `CARGO_NET_OFFLINE=true` to forbid
downloads. A complete cached assembly works offline. A cache miss fails rather
than choosing a stub or searching another checkout.

`NRD_SDK` / `OMM_SDK` / `WAVEWORKS_SDK` and
`NVIDIA_SDK_ROOT/<sdk>/<version>` remain explicit prepared-tree overrides and
take precedence over acquisition. Overrides are validated but never patched,
relocated, or stamped by the resolver.

Required files are checked for absence, emptiness, and Git LFS pointers. Override
provenance is not cryptographically authenticated.

> [!WARNING]
> Overrides are trusted local inputs. Cached trees are likewise assumed locally
> trusted after verified acquisition. Do not use untrusted SDK trees, which
> contain build scripts and native code.

## WaveWorks 2.2.0

`waveworks` resolves the MIT-licensed [WaveWorks-Library source tree](https://github.com/NVIDIA-RTX/WaveWorks-Library/tree/1b2ea624758041c86ff15d2d0da172288aee9a56).
The codeload ZIP has SHA-256 `dd4323cd9b7af96ed497bf95932f5ca8b846423bf3382edfd6c870e9b99c12c1`.
`WAVEWORKS_SDK` points to the extracted SDK root containing `Include`, `Source`,
`CMakeLists.txt`, `ShaderCompilation.cmake` and `LICENSE.txt`. Stage its MIT
notice with `nvidia-sdk stage waveworks` when distributing the static library.

The native binding builds with CMake 3.16+, C++14 and a SPIR-V capable DXC
on `PATH` for x86-64 GNU Linux. On x86-64 MSVC Windows, install Windows SDK
DXC and set `VULKAN_SDK` for its `Bin/dxc`. Generated shaders and libraries
stay in Cargo's build directory. `nvidia-waveworks` enables `native` by default.
Unsupported targets, `DOCS_RS` and builds without `native` expose a stub with
`AVAILABLE == false`.

```sh
cargo run -p nvidia-sdk -- verify waveworks --target x86_64-pc-windows-msvc
cargo test -p nvidia-waveworks --lib local_only_dispatches
```

The test creates a local simulation and inspects its output dimensions,
SPIR-V and mip bindings. It runs without creating a GPU device.

## NRD 4.18.0

The assembled tree contains NVIDIA-RTX/NRD `v4.18.0` sources, including
`Include`, `Integration`, `Source`, `Shaders`, `Resources`, its CMake files and
license. The resolver assembles complete upstream dependency trees under `deps`,
retaining their licenses.

> [!IMPORTANT]
> Explicit overrides must provide the dependency layout below. A prebuilt NRD
> library alone is insufficient.

<details>
<summary>NRD dependency revisions and sse2neon provenance</summary>

| Directory | Official Repository | Reference Revision |
| --- | --- | --- |
| `deps/nri` | https://github.com/NVIDIA-RTX/NRI | `v191` |
| `deps/shadermake` | https://github.com/NVIDIA-RTX/ShaderMake | `3f01623a76b092ac127d2debd79a672f55d77665` |
| `deps/mathlib` | https://github.com/NVIDIA-RTX/MathLib | `e3eee9362880b708a315b9946df51dae332bb46f` (`v11`) |
| `deps/vulkan-headers` | https://github.com/KhronosGroup/Vulkan-Headers | `v1.4.367` |
| `deps/vma` | https://github.com/GPUOpen-LibrariesAndSDKs/VulkanMemoryAllocator | `0f1a757da579831283413295cc7f3b47eb521c77` |
| `deps/sse2neon` | https://github.com/DLTcollab/sse2neon | `13a42df35dc7fcc94f987568e7274a998bb6cc86` |

The sse2neon commit is explicitly pinned, not resolved from `master` at build
time. Its header SHA-256 is
`44b9fa3dec3a52ea473246e04b9f692a4e5b0ed654299eef7fe7ec3049e223e0`.

It is not byte-identical to the Retro reference header
(`fab5e1be095ce8db9d2ab0c1fe0b2c6f2a34657b43ce83688e8c84224806df38`).
The audit found differences in ARMv7 movemask code and cache-flush compiler
branch ordering, not the Apple ARM64 branches used here.

</details>

Actual Apple builds still require platform validation.

`Shaders/NRDConfig.hlsli` is generated by upstream CMake. It is intentionally not
required before the first build.

Build requirements: CMake 3.30+, a native C++ compiler, and SPIR-V-capable DXC
from the Vulkan SDK (`dxc` on PATH on Linux/macOS, `VULKAN_SDK/Bin/dxc` on
Windows).

The wrapper builds NRD, NRI, ShaderMake, and the bridge statically in Cargo's
output directory. It embeds SPIR-V and forces FetchContent offline.
It uses normal encoding 4 and roughness encoding 1, matching the reference.

The native bridge still exposes only RELAX diffuse/specular SH. Its resource and
settings interface is unchanged; the new `motionVectorBias`, `inputRectOrigin`,
and `outputRectOrigin` fields retain zero defaults. NRD 4.18's upstream time-based
accumulation is retained, so unchanged settings do not imply identical output.
Upstream CMake supplies `NRD_INTERNAL` and the new shader resource/permutation
definitions. The bridge disables `NRD_SUPPORTS_QUAD_INTRINSICS`: only REBLUR uses
those intrinsics, and RELAX SH therefore keeps its existing Vulkan feature
requirements without `VK_KHR_compute_shader_derivatives`. Unused NRI Metal and
WebGPU backends are explicitly disabled; macOS continues to use Vulkan/MoltenVK.

The November 2, 2026 update verified actual downloads of the NRD, NRI, ShaderMake,
Vulkan-Headers, and VMA archives against the SHA-256 pins in `sdk-lock.toml`.
NRD's official 4,814,258-byte tagged archive is pinned as
`d9cb9476c11a8773bfe32d99d26e7038bac0ef3e09957f63e35c3b0fe9f29790`.
The dependency revisions follow NRD 4.18.0 and NRI v191's upstream CMake files;
the MathLib and sse2neon pins are unchanged.

With normal encoding 4, upstream `CompareMaterials` expands to scalar `true`.
Five new vector constructors in `Shaders/RELAX_TemporalAccumulation.cs.hlsl` then
fail Vulkan SDK DXC compilation. The acquisition recipe changes only those five
`float3(...)` / `float4(...)` constructors to `(float3)...` / `(float4)...` casts,
which allow scalar replication while retaining component-wise conversion for
encodings with material IDs. The normal encoding and comparison expressions are
unchanged. Each preimage must occur exactly once; patches are included in the
cache identity and applied only to fresh acquisition staging. Explicit SDK trees
must already contain these corrections and are never patched by the resolver.

The upstream shader file has SHA-256
`c177db8caf75a66f04fd6ad09ca77ee76e742f3fc49083f6024593d06832dec7`;
the prepared file has SHA-256
`c99ab991826f566a625186a0176fc9fde0f9d259c2a6e0caf84f2914857c3cea`.
A full-file comparison confirmed exactly the five recorded substitutions.

NRI's GCC `maybe-uninitialized` and Clang `inconsistent-missing-override`
diagnostics remain visible but are not promoted to errors on the NRI targets.

Native targets remain x86-64 GNU Linux, x86-64 MSVC Windows, and Apple silicon
macOS. macOS also needs the Apple SDK/frameworks and a Vulkan implementation
such as MoltenVK at runtime. Intel macOS remains an NRD stub, as in Retro.

`--no-default-features` selects the NRD stub without inspecting SDK files.

### NRD Validation on November 2, 2026

On x86-64 GNU Linux, using GCC 14.2, CMake 3.31.6, and Vulkan SDK 1.4.350.1 DXC:

- Hash-verified acquisition and offline reuse of the patched source assembly passed.
- NRD SPIR-V compilation, native static-library linking, and targeted FFI-layout,
  Vulkan-version/extension, queued-evaluation-capacity, active-rectangle, and
  source-watch tests passed. These native tests do not dispatch GPU work.
- Resolver tests passed for version pins, the complete dependency closure, exact
  shader corrections, and patch-dependent cache identity.
- Retro's graph-enabled `cargo check --locked -p gpu-denoise --lib` passed.
- Generated shader configuration was checked for normal encoding 4, roughness
  encoding 1, and disabled quad intrinsics.

Windows/macOS native builds and in-game GPU, visual, and performance validation
were not run. No full test suite or game-readiness claim is implied.

## OMM 1.10.0

Enable the `native` feature. Both Intel and Apple silicon native-host builds
compile the CPU baker statically. Cross-target builds retain the reference's
stub behavior.

Xcode command-line tools and a C++20 compiler are required.
No GPU shader compiler or generated GPU shader blobs are needed.
The existing `cc` build does not run upstream's CMake project, so its new
CMake 4.1 minimum does not apply to this CPU-only integration. Compiler flags,
CPU-baking configuration, and conservative input validation are unchanged.

<details>
<summary>macOS OMM source layout, dependency pins, and portability patches</summary>

The resolver assembles `include/omm.h`, `include/omm.hpp`, `LICENSE.txt`, and
`source/omm-lib/{src,shaders}` from NVIDIA-RTX/OMM commit
`dfa2e3b75053df1644725efd9eafa4a8dce365ab` (`1.10.0`), plus these dependencies:

| Directory | Official Repository | Commit |
| --- | --- | --- |
| `source/third-party/glm` | https://github.com/g-truc/glm | `6f14f4792a0cde5d0cf2c910506724d61cb95834` |
| `source/third-party/stb` | https://github.com/nothings/stb | `2c980bb59875b0d32144a71867fbdebb2f77cd20` |
| `source/third-party/xxhash` | https://github.com/Cyan4973/xxHash | `680bf463fa1ca0461b9a7c2dab7556e1f54cf4cf` |
| `source/third-party/lz4` | https://github.com/lz4/lz4 | `0774d05537f9762f838f7ab541b7765f1a729cb5` |

Use GLM's repository root (containing `glm/glm.hpp`). Place only LZ4's `lib/lz4.c`,
`lib/lz4.h`, and `lib/LICENSE` directly in the `lz4` directory.

The recipe selects these files explicitly. Copying the entire `lib/` would
introduce an older `xxhash.h` that shadows the separately pinned xxHash dependency.
Other dependency directories contain the corresponding upstream headers and
sources directly.

The recipe applies both existing portability fixes in
`source/omm-lib/src/std_allocator.h`:

- Add `#include <stdint.h>` before the vector include.
- Replace `#elif __linux__` with `#elif defined(__linux__) || defined(__APPLE__)`.

Each preimage must occur exactly once or acquisition fails. These patches affect
only the freshly extracted cache assembly, never explicit overrides.

GPU precompiled shader macros remain undefined. The reference's SPIR-V
binding-shift defines are preserved.

</details>

> [!IMPORTANT]
> Retain dependency license files. Prepared overrides must already contain both
> portability fixes described above.

On macOS, `bundled_backend_path()` returns the prepared SDK directory, not a
dynamic library. Pass it to `Baker::new` as with the reference implementation.
The compiled CPU baker does not load a runtime library on macOS.

On Linux and Windows the helper returns the resolved absolute shared-library
path (`lib/libomm-lib.so.1.10.0` or `bin/omm-lib.dll`). Applications must
distribute the library when moved away from the SDK cache. They must supply its
deployed absolute path. The bridge checks both the SDK headers and the loaded
runtime for exactly 1.10.0.

### OMM Validation on November 2, 2026

On x86-64 GNU Linux:

- The downloaded Linux and Windows binary archives matched GitHub's published
  release-asset SHA-256 digests. Resolver acquisition verified the source and all
  four dependency archives against `sdk-lock.toml`; offline reuse passed for all
  four supported target triples.
- Linux and source `omm.h` files were byte-identical; the Windows header differed
  only in CRLF line endings.
- Targeted resolver version-pin, archive-hash, dependency-closure, and
  source-recipe cache-identity tests passed.
- Native transparent/opaque baking passed, including reading owned output after
  dropping the texture and baker. Targeted mip-input, subdivision-arithmetic,
  texel-bound, and FFI-layout tests passed.
- The prepared macOS assembly retained both allocator patches and dependency
  licenses. Its eight upstream C++ translation units matched the existing build
  list. Those files, the static bridge, LZ4, and xxHash passed Clang 19.1.7
  Linux-host syntax checks; these are not Apple compilation or linking checks.
- Retro's four OMM cache/recipe/output tests and two pack action-key tests passed
  with `nvidia-omm-baker` enabled. The new recipe and SDK-sensitive pack keys
  prevent reuse of 1.9.2 bake results without deleting existing caches.

Windows/macOS native builds and execution, asset rebaking, and in-game GPU,
visual, and performance validation were not run. No full test suite or
game-readiness claim is implied.

## SHARC 1.8.3

SHARC is acquired as an unmodified shader-only SDK, not a renderer abstraction
or native library. All target triples use the same `shader-source` artifact
(`targets = ["*"]`). Native SDK artifacts still require exact target matches.

No CMake, C++ compiler, source assembly, or runtime staging is involved.

<details>
<summary>SHARC archive URL and verified hash</summary>

The official archive is
`https://codeload.github.com/NVIDIA-RTX/SHARC/zip/4e21b585c33c83d723ca9a1e11bbb1090d145793`.
Its SHA-256, verified from an actual download, is
`2fce446623df71f6cb6217da300422a0b4cfb7d7dca92d8111708dc030d60b4c`.

The ZIP wraps the official tree in
`SHARC-4e21b585c33c83d723ca9a1e11bbb1090d145793/`. The resolver removes only
that archive wrapper.

</details>

`ResolvedSdk.path` is the SDK root, with this layout:

```text
<resolved.path>/
  License.md
  include/
    HashGridCommon.h
    HashGridTypes.h
    SharcCommon.h
    SharcGlslHelpers.h
    SharcTypes.h
```

The complete upstream tree, including documentation and copyright/license
notices, is retained in the cache. All five headers and `License.md` are required
for validation.

Point `SHARC_SDK` at the SDK root, not its `include` directory.
`NVIDIA_SDK_ROOT/sharc/1.8.3` accepts the same layout.

Acquired roots are at
`<cache>/sharc/1.8.3/<archive-sha256>`, shared across targets. Overrides remain
trusted, validated, and unmodified, with the usual cache and offline rules.

```sh
cargo run -p nvidia-sdk -- path sharc --target x86_64-unknown-linux-gnu --json
cargo run -p nvidia-sdk -- verify sharc --target aarch64-apple-darwin --offline
cargo test -p nvidia-sdk --test sharc
cargo test -p nvidia-sdk --test sharc fresh_sharc_acquisition_then_offline_reuse -- --ignored
```

Before removal of Retro's retained SDK, a recursive byte-for-byte comparison
against `include/nvidia/sharc/1.8.3/include` found all five headers identical,
with no missing or extra headers. No Retro files were changed by this acquisition
migration. No SHARC payloads are checked into this repository.

> [!IMPORTANT]
> SHARC remains governed by the upstream NVIDIA RTX SDKs License in `License.md`.
> Preserve that license and header notices when redistributing.

## DLSS and Streamline Archive Verification

The November 2, 2026 update pins the official October 16 releases:

- DLSS `v310.9.16`, commit `9981c6350dc58c0ce21f024fd65e31e851c31689`:
  `https://codeload.github.com/NVIDIA/DLSS/zip/refs/tags/v310.9.16`.
  The downloaded archive is 718,535,894 bytes; its SHA-256 is
  `418d6c685b062855f970d55d1e172eff834658a17b3483aaffddf44d5b0cb026`.
  Use the tagged SDK archive, not the Linux demo ZIP, to retain headers, the NGX
  static library, and both release and development Ray Reconstruction runtimes.
- Streamline `v2.14.16`, commit `625db07d4bca5abc67d781c42af7e7fb0761f1b6`:
  `https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip`.
  The downloaded x86-64 archive is 276,016,170 bytes; its SHA-256 is
  `32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b`,
  matching GitHub's published release-asset digest. The six selected production
  DLLs and all four upstream license/notice files remain present.

Both hashes were computed from actual official downloads. No SDK payloads are
stored in this repository. The bindings continue to request Ray Reconstruction
preset E; the newly available preset F is not selected by this SDK update.

The shared DLSS third-party notice retains the seven notices extracted from the
310.4.0 guide and adds the Vulkan-Headers notice from section 9.6.8 of the guide
shipped with 310.9.16. The same guide is included in Streamline 2.14.16. Both
integrations continue staging that shared notice alongside the acquired licenses.

The programming-guide PDF is byte-identical in both SDK archives, with SHA-256
`dca4d2e68ccedc04a431803595867a893474b1cce033e65a41e9eab9f6b436f8`.
All three retained shared-notice copies (both bindings and Retro's packaging copy)
match, with SHA-256
`6af5fb39a57f44edbbae80008a6e24884ed7e3f98adbf3b48437c585c8c1b5e5`.

### Validation on November 2, 2026

- Both SDKs were acquired through the resolver, including archive hash and
  required-input validation. Offline staging of the Linux release/development
  runtimes and Windows production runtime/notice set passed; staged files matched
  their acquired inputs by SHA-256.
- The targeted resolver pin, archive-hash, and runtime-profile tests passed.
- The DLSS CPU-only native helper regression passed against 310.9.16: 36 feature
  creations and 360 evaluations with intercepted GPU entrypoints. It checks that
  all five requested quality-mode presets remain E.
- Native Linux backend discovery passed with both release and development
  runtimes and the `vk-graph` feature disabled. Retro's graph-enabled
  `cargo check --locked -p gpu-denoise --lib` passed.
- Retro's targeted Steam packaging tests passed for exact Streamline version
  validation and the Linux/Windows runtime/notice inventories.

Native Windows compilation/execution and in-game GPU, visual, and performance
validation were not run. These checks do not establish game readiness.

### Historical Streamline 2.9.0 Hash Correction

The previous 145,132,904-byte Streamline 2.9.0 archive was verified as
`b7e4f31706cfacafba95d2d4abc2c9dcf2dc5fc58b2a6917c71f83051d271aa1`,
matching GitHub release asset `286152348`'s published digest. This corrected an
earlier manifest value that omitted a `c` and was only 63 characters long.
