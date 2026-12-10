# Changelog

Notable changes to simlab, newest first. The log starts at the first public release; the
history before it is in git. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) (before 1.0,
a minor version may change the experiment-file or lab-manifest formats, and says so here).

## [Unreleased]

The first public release, to be tagged `v0.1.0`.

### Added

- The MIT licence, a NOTICE for bundled third-party files, and `cargo deny` over the
  dependency licences.
- CI on every pull request (tests, clippy, `cargo deny`), with the slow coverage checks
  nightly; the quality gate names any check it skipped.
- A static build of the web page that runs entirely in the browser, deployed to GitHub
  Pages.
- `docs/ARCHITECTURE.md`, `docs/TESTING.md`, `CONTRIBUTING.md`, a code of conduct, and
  issue and pull-request templates.

### Changed

- `simlab -t` and every `--plot` write to the current directory instead of `~/Downloads`.
