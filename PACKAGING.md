# Package installation / 包管理器安装

The following commands work **after the first successful fork release**.
Package and binary name: seekfetch.

## Windows x64 (Scoop)

```powershell
scoop bucket add seekfetch https://github.com/NoRegret-L/seekfetch-rs
scoop install seekfetch/seekfetch
scoop update seekfetch
```

## macOS (Apple Silicon and Intel)

```sh
brew tap NoRegret-L/seekfetch https://github.com/NoRegret-L/seekfetch-rs
brew install NoRegret-L/seekfetch/seekfetch
brew upgrade NoRegret-L/seekfetch/seekfetch
```

Binaries target macOS 13 or newer; compatibility below the CI runner OS is unverified.
If you previously built upstream on macOS, re-enter saved API keys because the platform UUID is now used in key derivation.

## Ubuntu 22.04+ / Debian 12+ (amd64)

Download the DEB from the [fork release](https://github.com/NoRegret-L/seekfetch-rs/releases/latest).

```sh
sudo apt install ./seekfetch_0.6.1_amd64.deb
seekfetch --version
```

Replace the version for later releases. Local DEBs do not provide automatic APT updates.
Debian compatibility requires testing; the build runs on Ubuntu 22.04. Native Windows ARM and Linux ARM builds are not included.

## Publishing

1. Enable Actions in the fork; check CI and packaging jobs on the PR.
2. Merge into main. Update Cargo.toml and Cargo.lock to the same stable version for subsequent releases.
3. Push a matching vMAJOR.MINOR.PATCH tag from main. For the first release use v0.6.1.
4. Release builds and tests all platforms, generates checksums, publishes assets, and commits the Homebrew formula and Scoop manifest to main.
5. If the release upload succeeds but the manifest commit fails, download the release assets into dist and run python3 scripts/package-manifests.py vX.Y.Z NoRegret-L/seekfetch-rs dist . ; review and commit Formula/ and bucket/. Do not overwrite a published release.

No Homebrew Core or official Scoop bucket submission is included; initial tap/bucket registration is required. Existing install.sh uses upstream releases.

## CI performance

A single CI and Release workflow runs formatting first, then platform builds, tests and packaging once per PR revision or main update. New PR revisions cancel obsolete runs; tag publishing is serialized and is never cancelled by PR activity. Linux and macOS tests reuse the release profile dependencies. Windows keeps native tests and the GNU release executable smoke test. The pinned cargo-deb release binary is SHA256-verified, with a source-install fallback for incompatible runners. Generated manifest-only commits do not trigger a second full build. Publication remains tag-only (or manual dispatch with an existing tag).
