# Contributing to 8DoTs

First off, thank you for considering contributing to 8DoTs!  
Making energy consumption visible in software development is a massive challenge, and we need all the help we can get. Whether you're fixing a typo, optimizing a polling thread, or adding a new feature, your help is highly valued.

##  Good First Issues
If you are new to open source or just new to this project, don't be intimidated! We actively label issues that are perfect for beginners. 
Look for issues tagged with:
- 🟢 `good first issue`
- 🟡 `help wanted`

**Platform note:** Live Linux RAPL measurements require Linux with RAPL counters.
macOS and Windows installs are supported too, but hardware coverage is platform-specific.
To **contribute code and run tests**, you do **not** need special hardware: the test suite
uses mock device interfaces, so it can be run on Linux, macOS, or Windows.

##  How to Set Up Your Local Environment

### Prerequisites

- Python 3.9 or newer
- A current stable Rust toolchain (for example, install it with
  [rustup](https://rustup.rs/) and run `rustup default stable`)
- Git

The Rust toolchain is required because `pip install -e ".[test]"` builds the native
Python extension with Maturin.

1. **Fork and Clone the Repository**
   ```bash
   git clone https://github.com/YOUR-USERNAME/8DoTs.git
   cd 8DoTs
   ```

2. **Create and Activate a Virtual Environment**

   Linux or macOS:
   ```bash
   python3 -m venv .venv
   source .venv/bin/activate
   ```

   Windows PowerShell:
   ```powershell
   py -m venv .venv
   .\.venv\Scripts\Activate.ps1
   ```

3. **Install Dependencies (including test tools)**
   ```bash
   python -m pip install --upgrade pip
   python -m pip install maturin pytest psutil
   maturin develop --release --locked
   ```

   Or install the Python package directly in editable mode:
   ```bash
   python -m pip install -e ".[test]"
   ```

##  Running the Tests
We rely heavily on `pytest`. Because we mock the Linux `sysfs` and `psutil`
interfaces, the tests do not require physical energy hardware.
On Windows, tests that build Linux `sysfs` folder names (which contain `:`) are skipped.

Build both the Rust workspace and the native executable, then run the full
Python test suite:
```bash
cargo test --workspace --locked
cargo build --release --locked
python -m pytest -q tests
```

On Linux, integration tests that require the release binary should set
`DOL8_BIN` explicitly:
```bash
DOL8_BIN="$PWD/target/release/dol8" python -m pytest -q tests
```

On macOS, use:
```bash
DOL8_BIN="$PWD/target/release/dol8" python -m pytest -q tests
```

On Windows PowerShell, use:
```powershell
$env:DOL8_BIN="$PWD\target\release\dol8.exe"
python -m pytest -q tests
```
*Rule of thumb: If you add a new feature or fix a bug, please add a test for it! If you are unsure how to test it, open your PR anyway and ask for help.*

##  The Contribution Workflow

1. **Find or Open an Issue:** Check the [Issues tab](https://github.com/uyg7x/8DoTs/issues). If you want to work on something that isn't listed, open a new issue first so we can discuss it.
2. **Create a Branch:** Never work directly on the `main` branch.
   ```bash
   git checkout -b fix/issue-7-overlapping-text
   ```
   *(Tip: Name your branch after the issue number, e.g., `fix/issue-7` or `feat/issue-17`)*
3. **Make Your Changes:** Write clean, well-commented code.
4. **Commit and Push:** 
   ```bash
   git add .
   git commit -m "Fix overlapping text in terminal output (Closes #7)"
   git push origin fix/issue-7-overlapping-text
   ```
5. **Open a Pull Request (PR):** Go to your fork on GitHub and click "Contribute" -> "Open Pull Request". 

