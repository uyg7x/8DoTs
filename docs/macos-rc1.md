# macOS verification for 0.10.0-rc.1

The [RC1 release workflow](https://github.com/uyg7x/8DoTs/actions/runs/51346326497) passed on 23 December 2026 for commit [45f444c](https://github.com/uyg7x/8DoTs/commit/45f444c6472b5a7f6cbeace4d46103e44265a15b). The macOS 26 Apple Silicon runner passed **39 Rust tests with zero failures** and built the release workspace.

[![GitHub Actions showing successful macOS tests and release build](assets/rc1-macos.png)](https://github.com/uyg7x/8DoTs/actions/runs/51346326497/job/158630217137)

## Published downloads

Choose the file for your Mac from the [RC1 release](https://github.com/uyg7x/8DoTs/releases/tag/0.10.0-rc.1). Both downloads matched the published SHA-256 checksums. Both build jobs ran on Intel. The Apple Silicon binary was cross-compiled.

| Mac | Download | Build and architecture check |
| --- | --- | --- |
| Apple Silicon | [dol8-macos-arm64](https://github.com/uyg7x/8DoTs/releases/download/0.10.0-rc.1/dol8-macos-arm64) | [Passed](https://github.com/uyg7x/8DoTs/actions/runs/51346326497/job/158630217114) |
| Intel | [dol8-macos-amd64](https://github.com/uyg7x/8DoTs/releases/download/0.10.0-rc.1/dol8-macos-amd64) | [Passed](https://github.com/uyg7x/8DoTs/actions/runs/51346326497/job/158630216384) |

The [download smoke test](../.github/workflows/macos-downloads.yml) checks each file against its pinned digest and the runner's native architecture, launches it, and checks the CLI version and help. The CLI reports `dol8 0.10.0` for this candidate. See [workflow runs](https://github.com/uyg7x/8DoTs/actions/workflows/macos-downloads.yml) for the individual results.

A [separate gate job](https://github.com/uyg7x/8DoTs/actions/runs/51346326512/job/158630217289) was cancelled. The test count above comes from the completed macOS job inside the release workflow.

These checks cover the Rust CLI. Python agent integration, macOS Gatekeeper behavior after a browser download, and physical energy measurement accuracy require separate validation.
