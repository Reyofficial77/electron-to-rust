# Electron to Tauri Converter

<img src="assets/logo.svg" alt="ETR Converter logo" width="72" align="center"/>

## Interface preview

![ETR Converter interface preview](docs/ui-preview.svg)

A Tauri 2 desktop tool that scans an Electron project and generates a sibling `{name}-etr` project. The original is never modified.

## Development

Install Node.js 24, Rust stable and the platform prerequisites listed in the [Tauri guide](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev
```

Windows builds require the Microsoft C++ build tools and WebView2. If local installation is unavailable, run the **Windows build** GitHub Actions workflow and download its artifacts. CI runs tests and produces an executable and installers.

## Usage

Select a local Electron project folder or choose Git URL to download a public HTTPS repository into a selected folder. Git must be installed and on PATH. Review the scan and warnings, then start conversion. The generated folder is placed beside the source. Existing outputs are never overwritten. Review the generated migration report and build the output with `npm install` and `npm run tauri build`.

## Scope

The initial converter preserves frontend files and creates a Tauri shell. It migrates simple literal window settings and a narrow class of constant, zero-argument IPC bridges. It detects other Electron usage and reports manual migration work. Arbitrary main-process JavaScript, native modules and IPC behavior require manual porting. A generated project is not proof of behavioral equivalence.

## Documentation

- [Build and test guide](BUILDING.md)
- [Design](DESIGN.md)
- [Roadmap](ROADMAP.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [License](LICENSE)

## Git sources

GitHub, GitLab, Bitbucket and other HTTPS Git repository root URLs are supported. The repository is shallow-cloned into the selected download folder. Conversion creates a sibling `{name}-etr` folder. Existing folders are never overwritten. Private repositories, redirects, submodules and Git LFS downloads are not supported.
