# Agent notes

- Read [docs/contributing.md](docs/contributing.md) before you run the tests
  or change `ui/`, a golden file or a fixture. It says which test tools to
  install, how to run every test and how to rewrite each generated file.
- Only `src/spawn.rs` and its child modules start processes. Add a new
  kind of run there as its own operation, with the five items that PROC-2
  lists. A thread starts there too, or inside a `std::thread::scope` that
  joins it, as the server's threads do.
- Test names are sentences, and no test repeats what another proves.
- A deliberate shortcut gets a `RUST-10:` comment that says what it handles,
  what it misses and what replaces it.
