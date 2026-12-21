# Releasing Chronos

Chronos uses [Semantic Versioning](https://semver.org/): `MAJOR.MINOR.PATCH`.

- **PATCH** (`0.1.1`): backwards-compatible fixes.
- **MINOR** (`0.2.0`): backwards-compatible features.
- **MAJOR** (`1.0.0`): incompatible changes or a deliberate stable API/product milestone.
- Keep the `0.x` series while the product is pre-1.0; breaking changes may still occur between minor versions.

## Preparing a release

1. Choose the next version using the rules above.
2. Update the version to the exact same `X.Y.Z` value in all three files:
   - `package.json` → `version`
   - `src-tauri/tauri.conf.json` → `version`
   - `src-tauri/Cargo.toml` → `[package].version`
3. Include those version changes in the release commit merged to `main`.
4. Create and push an annotated Git tag from that commit:
   ```bash
   git checkout main
   git pull --ff-only
   git tag -a vX.Y.Z -m "Chronos vX.Y.Z"
   git push origin vX.Y.Z
   ```

## What happens automatically

Pushing a tag matching `vMAJOR.MINOR.PATCH` starts the GitHub Actions **Release** workflow. It verifies that the tag matches all three application version declarations, then builds and publishes:

- Linux: AppImage and DEB
- Windows: MSI and NSIS installer
- macOS: DMG

The workflow creates a GitHub Release named `Chronos vX.Y.Z` and attaches the platform installers. A mismatched tag/version fails before building, preventing incorrectly versioned releases.

Release builds run on version tags only; ordinary pushes and pull requests continue to use the existing CI workflow.
