# Building and testing

## Windows without Visual Studio

Use GitHub Actions on a Windows runner. Push this repository to GitHub, open Actions → Windows build, and run the workflow. Pushes and pull requests also trigger it. Successful pushes to main also publish a GitHub release. Download the portable executable or installers from Releases. Workflow artifacts remain available for other runs.

The portable executable needs the Microsoft Edge WebView2 Runtime on the destination computer. The artifact is unsigned and Windows may display a SmartScreen warning. GitHub Actions usage is subject to your account limits.

## Local development

Install Node.js 24 and Rust stable. On Windows, Tauri requires Microsoft C++ Build Tools with Desktop development with C++ and WebView2. The standalone Build Tools installation does not require the full Visual Studio IDE. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
cargo test --manifest-path engine/Cargo.toml
npm run build
npm run tauri dev
```

The conversion engine can be tested independently of Tauri. To inspect a project from the command line, run `cargo run --manifest-path engine/Cargo.toml --bin etr -- analyze PATH`. Replace `analyze` with `convert` to generate a sibling project.

The Windows workflow tests the engine, checks the interface, generates and checks a sample Tauri project, and builds the desktop converter. It also checks that the desktop process stays alive for eight seconds. This does not verify interactive GUI behavior.

## Automatic releases

After all Windows checks, tests, builds and startup checks pass on a push to main, the release job publishes the portable executable and installers to GitHub Releases. The first release uses the package version. Later releases increment the patch component of the highest stable vX.Y.Z tag. To start a new minor or major series, raise the version in package.json above the latest tag. The build applies the selected version to package, Cargo and Tauri metadata on the runner. Tags identify the source commit, and version changes are not committed back to main. Rerunning a tagged commit reuses its version and leaves an existing release intact. Pull requests and manual runs only build artifacts.

The release job needs contents: write permission for GITHUB_TOKEN. Repository or organization settings must allow that permission. Releases are unsigned.
