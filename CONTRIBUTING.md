# Contributing to simlab

Thank you for taking an interest. This page says how to set up, what a change has to
meet, and how to send it. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) explains how the code
is laid out and [docs/TESTING.md](docs/TESTING.md) how it is tested. Everyone taking part
follows the [code of conduct](CODE_OF_CONDUCT.md).

## Setting up

```bash
git clone https://github.com/smohler/simlab.git
cd simlab
mise install        # Rust with the wasm32-unknown-unknown target, just, bun, qlty, wasm-pack
just test           # the Rust tests and the web tests
just check          # the quality gate
```

Without mise, `rustup target add wasm32-unknown-unknown` and install wasm-pack yourself (see
[Toolchain](#toolchain)): the web page's engine is the Rust code compiled to WebAssembly, so
`just build::web`, `just test::web` and `just run::web` need both. `just` alone lists every
recipe; `cargo test --test it textbook` runs one area of the integration tests.

## What a change has to meet

The limits are in `quality.toml`, and `just check` enforces them:

- a function of at most 16 lines (17-20 warns);
- a file of at most 250 lines (251-313 warns);
- at most 16 files in a directory (`mod.rs` is not counted);
- cognitive complexity at most 15, and a CRAP score (complexity against test coverage)
  below 30;
- LCOM at most 2: the methods of one `impl` block should work on the same fields.

When a file outgrows its limit, split it and leave a header comment in the new file saying
what moved and that the move did not change behaviour. Code goes in the crate of the layer
it belongs to (docs/ARCHITECTURE.md, "Path indirection"); the CLI, the web page and the
desktop app are presentation layers over one engine, so logic another layer would need goes
in the shared crates.

Two things in the repository exist only for the gate. `.just/perl/` holds the Perl scripts
that turn clippy's, qlty's, fallow's and tsc's output into the gate's tables and its
verdict: Perl ships with macOS and every CI image, so the gate needs nothing extra to read
its own tools. `.qlty/qlty.toml` is committed because without a config file qlty prints
`No qlty config file found` and the LCOM check silently reports nothing.

## Tests

- **A new test must fail on the code before the fix.** Check it: run the test, revert the
  fix, and see it fail. A test that passes either way proves nothing.
- **Each scheduling rule is the algorithm its name says, on real inputs.** Its test asserts
  the algorithm's defining property on a timetable worked out by hand
  (`tests/it/textbook/`). docs/TESTING.md lists the forbidden bars: "the rules produce
  different numbers", a hand-built context the engine never builds, today's output
  recorded as the expected value, and an order driven by a label. Each once let fake rules
  pass hundreds of green tests.
- Integration tests are one target, `tests/it/main.rs`: add a suite as a file under its
  area and a `mod` line, not a new `tests/*.rs`.

## Numbers in comments

Comments and commit messages before the first public release cite internal tickets as
`S-123` or `B-28`, and rebuild "slices". Those trackers were never public and are not
coming back; read them as history. From now on, cite GitHub issues and pull requests
(`#123`).

## Reporting a bug

Use the issue templates, or the **Report a bug** button on the web page, which opens a
GitHub issue with what you did and what the page showed already written (you review it
before anything is sent). The button always reports to this repository, `smohler/simlab`,
even from a fork or a copy hosted elsewhere: it is a link in `web/lib/bugreport/issue.ts`.
If you run a fork and want reports for yourself, change `NEW_ISSUE` there.

## Sending a change

Open a pull request against `main`. The template asks for what changed and why, and for
the test that fails without the change. CI runs the tests, clippy, `cargo fmt --check` and
`cargo deny` on every pull request (see [CI](#ci)). Add a line under `[Unreleased]` in
`CHANGELOG.md` for anything a user of simlab would notice.

## Formatting

simlab does not use rustfmt. `rustfmt.toml` sets `disable_all_formatting = true`,
so `cargo fmt` and an editor's format-on-save leave every file as it is.

Why: the code is written densely on purpose, to stay inside the limits in
`quality.toml` (a function of at most 16 lines, a file of at most 250). rustfmt's
defaults would rewrite 460 of the 587 Rust files, and even
`max_width = 120, use_small_heuristics = "Max"` leaves 1 362 changed hunks.
Reformatting once would bury `git blame` and force the function-length limit to be
re-tuned; leaving rustfmt on without reformatting would make every format-on-save a
whole-file diff. So formatting is by hand:

- match the style of the file you are editing;
- keep a change's diff to the lines it means to change;
- do not reformat code you are not otherwise touching.

`cargo fmt --all --check` passes because nothing is formatted, and CI runs it so a
removed or edited `rustfmt.toml` is noticed.

## Toolchain

`mise install` installs every tool at the exact version `mise.toml` pins: Rust 1.94
with the `wasm32-unknown-unknown` target, just, bun, qlty and wasm-pack. Without mise,
install the same versions by hand (`rustup toolchain install 1.94 --target
wasm32-unknown-unknown`, then just, bun, qlty and wasm-pack at the versions in
`mise.toml`). There is deliberately no `rust-toolchain.toml`: rustup would then
switch every build in the checkout to 1.94 on its own, downloading it and rebuilding
`target/` from scratch for anyone already building on a newer stable. CI builds on 1.94,
so code that needs a newer compiler is caught there.

The desktop app (`just build::app`, `just run::app`, `just update::app`) and the
`flame` profiling mode are macOS only.

## The quality gate

`just check` runs clippy, CRAP (`cargo-crap` with `cargo-llvm-cov`), LCOM (`qlty`), the
TypeScript compiler, JS/TS health (`fallow`) and the file and directory limits in
`quality.toml`. A check whose tool is not installed prints `SKIPPED: <tool> missing`,
and the gate then says how many checks it skipped instead of `ALL CHECKS PASS`. With
`CI` set (`CI=1`, or `CI=true` as GitHub Actions sets it) a skipped check fails the gate.

## CI

Every pull request runs `.github/workflows/ci.yml` on Linux with the toolchain from
`mise.toml`: `just test::rust`, `just test::web`, `just test::cli`, `cargo fmt --all
--check`, clippy with `-D warnings` on the native build (every feature and target) and
on the wasm32 build, and `cargo deny check`. The coverage-based CRAP score and LCOM take
12-20 minutes, so `.github/workflows/quality.yml` runs them nightly instead.

## Releasing

- **One version.** `[workspace.package] version` in the root `Cargo.toml` is the only
  place it is written. Every crate inherits it, `simlab --version` prints it,
  `crates/desktop/tauri.conf.json` states none (so Tauri takes it, for the bundle and the
  About box), and the release tag is `v<version>`. `tests/it/release/version.rs` and the
  desktop crate's tests pin them equal.
- **Release notes.** `[Unreleased]` in `CHANGELOG.md` is kept complete; the release pull
  request only renames it `[<version>] - <date>`: the section already says the tag it
  becomes, and the link to that tag is already at the bottom of the file (the version test
  requires both). The notes of the GitHub release are that section. Bumping the version
  for the next release means a new `[Unreleased]` naming the new tag, and its link.
- **The app's identity.** The bundle identifier is `io.github.smohler.simlab`, a name
  under the project's own GitHub domain. It names the app's data directory and its WebKit
  storage, so it does not change once the app is installed anywhere.
- **One artifact.** `simlab.app` carries the CLI. `scripts/desktop.sh` builds `simlab` with
  the app's features (`cloud,cpsat`) and stages it where the bundle overlay's `externalBin`
  names it. Tauri then puts it in `Contents/MacOS/simlab`, beside the app's `simlab-desktop`.
  `scripts/frameworks.sh` links both binaries to the OR-tools copies in
  `Contents/Frameworks` (`@executable_path/../Frameworks`) and signs the CLI before the app.
  It then runs the CLI from a directory outside any checkout and fails if dyld loads
  anything from outside the bundle and the system. The Homebrew cask is meant to link that
  file onto `PATH` with `binary`.
- **Apple silicon only.** The app is built for `aarch64-apple-darwin`, and `desktop.sh`
  refuses another host. A universal build (`--target universal-apple-darwin`, `lipo` for
  the CLI) would need an x86_64 OR-tools beside the arm64 one to bundle, and Homebrew
  installs only the host's. It would also double the build. Homebrew is phasing out Intel
  macOS, so Intel Macs are not built for. The minimum is macOS 15.0
  (`minimumSystemVersion`), and the cask's `depends_on macos:` must say the same
  (`>= :sequoia`). It is set by what the app carries: Homebrew bottles OR-tools, abseil
  and protobuf for macOS 15 and later only, and those libraries need 15. The release
  workflow fails if any image in the bundle needs a newer macOS than `minimumSystemVersion`.
- **Signing.** A local build (`just build::app`) signs the app and every copy in it ad hoc,
  without the hardened runtime: under it, library validation refuses libraries with no
  Team ID, and an ad hoc signature has none. A release is signed with the project's
  Developer ID by `.github/workflows/release.yml`: every library first, then the CLI, then
  the app, with the hardened runtime on and no entitlements. The web content runs in
  WebKit's own processes, so the app needs none, and Tauri adds none. The signed app is
  then notarized and stapled.


### Cutting a release

1. **The release pull request.** `[workspace.package] version` in `Cargo.toml` already
   names the release (it was bumped when the last one was cut). Rename `## [Unreleased]`
   in `CHANGELOG.md` to `## [<version>] - <YYYY-MM-DD>`; its link at the bottom of the
   file is already there. If the version itself has to change (say a minor rather than a
   patch release), change it in `Cargo.toml`, and in the CHANGELOG's heading, its "to be
   tagged" line and its link, then run any cargo command (`cargo metadata --format-version 1
   > /dev/null`) so `Cargo.lock`'s own entries follow, and commit the lock; never
   `cargo update`, which would move pins such as `proc-macro-crate`. Merge it when CI is
   green.
2. **A dry run (optional).** Actions → Release → Run workflow on `main`
   (`gh workflow run release.yml --ref main`) does everything but publish, and uploads the
   zip as a workflow artifact. It takes about the same time as the release.
3. **The tag.** On the merged `main`:
   `git tag -a v<version> -m "simlab <version>" && git push origin v<version>`. The tag
   must be `v` followed by the workspace version, or the workflow stops.
4. **The workflow** (`.github/workflows/release.yml`, on `macos-15`, Apple silicon):
   - stops before building unless the tag is `v<version>`, `CHANGELOG.md` has a dated
     `## [<version>]` section, and all six Apple secrets are set: a release is never
     published unsigned;
   - installs the pinned toolchain with mise and OR-tools with Homebrew (whose version it
     records in the log, the summary and the release notes, since Homebrew installs only
     its current one), and builds the app with `scripts/desktop.sh`;
   - signs every bundled library, then the CLI, then the app with the Developer ID, the
     hardened runtime on and no entitlements, notarizes with `notarytool` and staples;
   - verifies: `codesign --verify --deep --strict`; no image in the bundle needs a newer
     macOS than `minimumSystemVersion`; every image carries the app's Team ID and the
     hardened runtime; `spctl -a -vv` says `accepted`, `source=Notarized Developer ID`;
     the bundled `simlab --version` is the tag's version; and the bundled CLI plans a day
     with CP-SAT from outside the checkout;
   - packages `simlab-<version>-macos-arm64.zip` (`ditto -c -k --keepParent`) and its
     `.sha256`, and creates the GitHub release `v<version>` with both attached and the
     CHANGELOG section, plus a line naming the macOS and OR-tools it was built with, as
     its notes.
5. **The tap.** Once `smohler/homebrew-tap` exists (#10), the release reaches Homebrew
   through a pull request on the tap that sets `version` and `sha256` in
   `Casks/simlab.rb` (the hash is the release's `.sha256` asset); the owner merges it when
   `brew audit --cask --strict --online simlab` and `brew style` are clean. The cask's
   `livecheck` reads the latest GitHub release, so `brew livecheck` names a release the
   cask has not caught up with.
6. **The next version.** Right after, a pull request bumps `[workspace.package] version`
   and opens a new `## [Unreleased]` saying the tag it is to become, with that tag's link
   at the bottom (the version test requires both).

A release that fails is fixed on `main` and tagged again: delete the tag
(`git push --delete origin v<version>`, `git tag -d v<version>`) and push it anew once
the fix is merged. A release is never edited or uploaded by hand.

### The owner's one-time setup (#4)

Signing and notarization need an Apple Developer ID. Once:

1. Enrol in the Apple Developer Program (individual).
2. Create a **Developer ID Application** certificate and export it, with its private key,
   from Keychain Access as a password-protected `.p12`.
3. Create an App Store Connect API key with the Developer role, for `notarytool`;
   download its `.p8` (it can be downloaded once) and note its Key ID and the Issuer ID.
4. Add six repository secrets (Settings → Secrets and variables → Actions, or `gh secret
   set`):

   | Secret | Value |
   |---|---|
   | `APPLE_CERTIFICATE` | the `.p12`, base64 (`base64 -i cert.p12 \| gh secret set APPLE_CERTIFICATE`) |
   | `APPLE_CERTIFICATE_PASSWORD` | the `.p12`'s password |
   | `APPLE_SIGNING_IDENTITY` | `Developer ID Application: <name> (<TEAMID>)`, as `security find-identity -v -p codesigning` prints it |
   | `APPLE_API_KEY` | the `.p8`, base64 (`base64 -i AuthKey_<id>.p8 \| gh secret set APPLE_API_KEY`) |
   | `APPLE_API_KEY_ID` | the API key's Key ID |
   | `APPLE_API_ISSUER` | the Issuer ID |

5. Note the Team ID: the cask's caveats and `codesign -dv simlab.app` name it.

The workflow reads all six or none: with none, a dry run builds an unsigned app and says
so in its summary, and a tag fails before building; with some but not all, every run
fails and names them.

## The demo

`.github/workflows/pages.yml` builds the static page (`SIMLAB_STATIC=1 just build::web`)
on every push to main, stages only the files the page loads (`web/tools/stage.ts`, which
also stamps the staged pages with the build's commit) and deploys them to GitHub Pages
while the repository is public. To check a demo build locally:
`SIMLAB_STATIC=1 just build::web && bun web/tools/stage.ts "$(git describe --always --dirty)" _site`,
then serve `_site/` with any static file server.
