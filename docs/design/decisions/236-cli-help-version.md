# `--help` and `--version` on every `tswift` command (#236)

`tswift run|build|test|setup` accept `-h`/`--help`, which prints that command's usage and options
and exits with status 0, and `-V`/`--version`, which prints what `tswift --version` prints. The flag
is looked for before `--` and, for `run`, before the program, because the arguments after
`tswift run app.tswift` belong to the program. In package mode `tswift run --help` is the
command's help, not an argument to the package's program. To pass `--help` to the program there,
write `tswift run -- --help`.

The texts live in `crates/tswift/src/help.rs`, with unit tests. The top-level `tswift --help`
points to `tswift <command> --help`.
