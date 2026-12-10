# simlab: five commands. Each is a module: `just build` runs its first recipe, and
# `just build::web` (or `just build web`) runs one by name. `just` alone lists them all.

# Compile: CLI, server and web page
mod build '.just/build.just'
# Run the tests
mod test '.just/test.just'
# Static analysis and limits
mod check '.just/check.just'
# Run the simulator, web page or desktop app
mod run '.just/run.just'
# Rebuild what you use and make it live
mod update '.just/update.just'

# `just clean`, unlisted so the menu stays at five.
[private]
alias clean := build::clean

[private]
default:
    @just --list --list-submodules --unsorted
