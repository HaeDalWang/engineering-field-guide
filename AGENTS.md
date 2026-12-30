# Engineering Field Guide

- Core rule: no evidence, no claim. Levels (L0-L3), comparisons and recommendations are computed by `efg` from `evidence/`. Never write them by hand in `guide/`.
- `evidence/` is append-only. Never edit, delete or rename anything in it, failed experiments included. To correct a result, fix the definition in `evals/` and run again.
- Commit the definition before the run that counts. A run on an uncommitted definition cannot reach L3.
- Expected answers come from how the data was built, never from a candidate tool.
- A candidate that gives a wrong answer gets no timing. Keep that gate when you touch the runner.
- Timed runs must have the machine to themselves: do not build or run other experiments at the same time.
- Synthetic or self-made data only. No customer names, real account IDs, real logs or home folder paths. Example values: account `111122223333`, key `AKIAIOSFODNN7EXAMPLE`.
- Code comments, CLI messages and reports are in Korean; identifiers and JSON/TOML keys are in English.
- `cloudtrail-key-activity` needs DuckDB 2.0.1 on `PATH`; without it that candidate is recorded as unavailable. Project-local install: `UV_TOOL_DIR=.tools/env UV_TOOL_BIN_DIR=.tools/bin uv tool install duckdb-cli==2.0.1`, then `PATH="$PWD/.tools/bin:$PATH"`.
- Changing what `report.md` says needs a higher version in `Cargo.toml`: `check` renders the committed reports again and compares them when the version is the same.
- Check with `cargo test` and `cargo run -- check`.
- Do not push, publish or create a remote without the owner's word.
