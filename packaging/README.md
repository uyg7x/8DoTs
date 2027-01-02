# Distribution packaging

The release workflow renders every package-manager manifest from the same
`checksums.txt` that ships with the GitHub release, so hashes cannot drift:

| Channel | How to install | Manifest |
| --- | --- | --- |
| One-line installer | `curl -fsSL .../install.sh \| sh` / `irm .../install.ps1 \| iex` | root `install.sh`, `install.ps1` |
| Docker | `docker run --rm -v /sys/class/powercap:/sys/class/powercap:ro ghcr.io/uyg7x/dol8 doctor` (Tier D estimate unless the host powercap is mounted; udev rules stay on the host) | `Dockerfile` |
| Homebrew | `brew install <rendered dol8.rb>` (or publish to a tap) | `packaging/homebrew/dol8.rb.in` |
| Scoop | `scoop install <rendered dol8-scoop.json>` (or publish to a bucket) | `packaging/scoop/dol8.json.in` |
| winget | `winget install uyg7x.8DoTs` once the manifest is submitted | `packaging/winget/uyg7x.8DoTs.yaml.in` |
| Cargo | `cargo install --path crates/dol8-cli --locked` (from a checkout) | `crates/dol8-cli/Cargo.toml` |

## Rendering locally

```bash
python packaging/render.py \
  --version 0.10.0 \
  --checksums dist/checksums.txt \
  --out-dir dist/packaging
```

`checksums.txt` must contain `sha256sum`-style lines for `dol8-linux-amd64`,
`dol8-macos-arm64`, `dol8-macos-amd64`, and `dol8-windows-amd64.exe`.
The script fails loudly if any hash is missing or a placeholder is unresolved.

> [!NOTE]
> Publishing to a Homebrew tap, Scoop bucket, or the winget-pkgs repository
> still needs one maintainer PR per channel; the rendered files are attached to
> each release so that submission is a copy/paste, not a re-hash.
