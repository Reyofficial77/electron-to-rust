# Building and testing

## Windows without Visual Studio

Use GitHub Actions on a Windows runner. Push this repository to GitHub, open Actions → Windows build, and run the workflow. Pushes and pull requests also trigger it. Download the windows-portable artifact for the executable or windows-installers for the installers.

The portable executable needs the Microsoft Edge WebView2 Runtime on the destination computer. The artifact is unsigned and Windows may display a SmartScreen warning. GitHub Actions usage is subject to your account limits.

## Local development

Install Node.js 22 and Rust stable. On Windows, Tauri requires Microsoft C++ Build Tools with Desktop development with C++ and WebView2. The standalone Build Tools installation does not require the full Visual Studio IDE. See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
cargo test --manifest-path engine/Cargo.toml
npm run build
npm run tauri dev
```

The conversion engine can be tested independently of Tauri. To inspect a project from the command line, run `cargo run --manifest-path engine/Cargo.toml --bin etr -- analyze PATH`. Replace `analyze` with `convert` to generate a sibling project.

The Windows workflow tests the engine, checks the interface, generates and checks a sample Tauri project, and builds the desktop converter. It also checks that the desktop process stays alive for eight seconds. This does not verify interactive GUI behavior.
