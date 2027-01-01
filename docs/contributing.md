# Contributing to flightdeck

This doc says how to run flightdeck's tests and rebuild its embedded page.

## Test tools

- Run `scripts/install-test-tools.sh` once before the tests. It installs
  `shelf` and `reading` under `target/test-tools/bin`, and tests that need
  them fail without them.
- Move the crumbkit commit in `scripts/install-test-tools.sh` and the
  schema copies in `tests/fixtures/crumbkit/` together, and say so in the
  pull request.

## The page in `ui/`

- Building flightdeck never runs Node, because the built page is committed
  in `ui/dist`.
- Before you push a change to `ui/`, run the checks and rebuild `ui/dist`
  from `ui/`:

  ```sh
  cd ui
  pnpm install --frozen-lockfile
  pnpm run lint && pnpm run typecheck && pnpm run knip && pnpm test
  pnpm run build
  ```

- A new built file under `ui/dist` needs its entry in `src/server/assets.rs`.
- Commit `ui/dist` with the change. CI's `ui` job fails when the committed
  files differ from a fresh build.

## Acceptance tests

- `pnpm run acceptance` runs the Playwright smoke specs against
  `target/debug/flightdeck` and `target/test-tools/bin/shelf`, so build
  flightdeck and install the test tools first.
- `ui/tests/fixtures/shelf-model.json` is the server's `/api/model` reply
  for `shelf`. Rewrite it with `FIXTURES=overwrite pnpm run acceptance`,
  then `pnpm run fix`.
