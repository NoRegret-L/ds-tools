# ds-tools installation / 安装

Repository and package: `ds-tools`. Installed executable: `ds`.

## Windows x64 (Scoop)

```powershell
scoop bucket add ds-tools https://github.com/NoRegret-L/ds-tools
scoop install ds-tools/ds-tools
ds --version
```

Use `scoop update ds-tools` to upgrade. The legacy seekfetch package is not automatically uninstalled.

## macOS (Apple Silicon and Intel)

```sh
brew tap NoRegret-L/ds-tools https://github.com/NoRegret-L/ds-tools
brew install NoRegret-L/ds-tools/ds-tools
ds --version
```

Use `brew upgrade NoRegret-L/ds-tools/ds-tools`. macOS deployment target is 13.0; older supported OS versions require runtime testing. ARM64 is cross-compiled on Intel, with a Mach-O architecture check and ad-hoc signing, not Developer ID notarization. Native Apple Silicon tests are available via the separate manual workflow.

## Ubuntu / Debian (amd64)

Download the DEB from [Releases](https://github.com/NoRegret-L/ds-tools/releases/latest).

```sh
sudo apt install ./ds-tools_0.8.0_amd64.deb
ds --version
```

Built and smoke-tested on Ubuntu 22.04 in the release workflow; Debian runtime compatibility is not independently tested. Local DEBs do not provide automatic APT updates. No Windows/Linux ARM64 package yet.

## Data migration

Close the old program before running ds. Missing ds-tools config, cache and data directories are copied from the legacy seekfetch directories; existing destination directories are skipped, originals are retained, and symlinks are not copied. An explicit custom cache path is retained. The original credential KDF salt remains unchanged for compatibility. No seekfetch binary alias is distributed.

## CI and release

PRs and main pushes run formatting and Linux tests only. Tags build the full Linux/Windows GNU, macOS Intel and macOS ARM64 release packages, test Linux and Intel natively, run the Windows release executable, generate formula and bucket manifests, and check SHA256 before publishing. ARM64 test binaries compile but do not execute in the main workflow. Windows native unit tests remain a release job. Thin LTO and default release codegen parallelism reduce compile pressure; runtime speed and binary size are not benchmarked. Existing Rust cache and verified prebuilt cargo-deb are retained.

Create a stable tag matching Cargo.toml on main after fast CI passes. Release uses the renamed repository and writes Formula/ds-tools.rb and bucket/ds-tools.json to main only after uploading verified assets. Generated manifest-only changes do not trigger fast CI.

No official Homebrew Core or Scoop main submission is included; register the tap/bucket first. For a failed manifest push after release upload, generate the manifests from the existing release assets with scripts/package-manifests.py; never replace a published release silently.
