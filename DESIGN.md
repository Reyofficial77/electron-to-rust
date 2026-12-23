# Design

## Architecture

The React interface calls Tauri commands for folder analysis and conversion. Rust owns filesystem operations, path validation, scanning and generation. Long-running work runs on a blocking worker and emits progress events.

## Pipeline

1. Validate the selected directory and locate package.json.
2. Inspect dependencies, scripts and source files, skipping dependency and build directories.
3. Report detected Electron features and migration warnings.
4. Create a new output directory, copy frontend files and generate Tauri configuration, Rust entry points and a migration report.
5. Remove the newly created output on a generation error.

## Boundaries

The source is read-only. Symlinks are skipped. Existing destinations are rejected. No source scripts are executed during scanning or generation. Generated code is a starting point and requires review. Build validation is performed separately in CI or by the user with the appropriate toolchain.

## Compatibility

The first implementation supports static HTML and Vite-style frontends. Electron main/preload processes are excluded from the generated frontend and reported for manual migration. Framework-specific bundling and Electron API replacements may require adjustments.

## Automatic mappings

Literal BrowserWindow width, height and title settings are copied when recognized. A single preload bridge with zero-argument methods calling literal IPC channels can be migrated when every handler returns a simple constant. Other handlers and system integrations require manual work. The scanner uses conservative text patterns, so review generated behavior.

## Generated Windows workflow

Each conversion includes a GitHub Actions workflow that builds the generated Tauri application on Windows using Node.js 24 and stable Rust. It uploads the portable executable and installers as workflow artifacts.
