# Engineering Field Guide

- Core rule: no evidence, no claim. Levels (L0-L3), comparisons and recommendations are computed by `efg` from `evidence/`. Never write them by hand in `guide/`.
- A page or skill is accepted only if an AI agent that gets it beats the same agent with no context: pass rate at least 30 points higher, or no fewer right answers and at least 30% less time or cost. `efg check` enforces it. Compare on `claude-sonnet-5-6` or a stronger model, never a smaller one: people do not give this work to small models, and beating one proves little. Pick problems an unaided agent finds hard: run the `without-` side first and drop the topic if it already answers well and quickly.
- What the agent gets must not contain the answer of a compared case, and both sides must get the same model, prompt, tools and data.
- Every submission is judged by a separate agent with docs/REVIEW.md. Never give that agent the author's reasoning.
- `evidence/` is append-only. Never edit, delete or rename anything in it, failed experiments included. To correct a result, fix the definition in `evals/` and run again.
- Commit the definition before the run that counts. A run on an uncommitted definition cannot reach L3.
- Expected answers come from how the data was built, never from a candidate tool.
- A candidate that gives a wrong answer gets no timing. Keep that gate when you touch the runner.
- Timed runs must have the machine to themselves: do not build or run other experiments at the same time.
- Synthetic or self-made data only. No customer names, real account IDs, real logs or home folder paths. Example values: account `111122223333`, key `AKIAIOSFODNN7EXAMPLE`.
- Code comments, CLI messages and reports are in Korean; identifiers and JSON/TOML keys are in English.
- Everything people read (guide, README, `about` texts, reports, CLI messages) must be clear to an engineer who sees this project for the first time: short sentences in 합니다 form and the words engineers really say. Use 테스트, 방법, 케이스, 테스트 기록, 검증 단계, 테스트 정의, 측정, exit code. Do not use 평가, 후보, 시행, 판, 근거, 등급, 견주다, 정상 종료, and do not force pure Korean words. Before a new text is published, let a reader who gets only that text read it cold, and fix what they had to guess.
- In `eval.toml` the part of a case's `about` before ` (` is its short name: it becomes a table head. Put the explanation in the parentheses.
- `cloudtrail-key-activity` needs DuckDB 2.0.1 on `PATH`; without it that candidate is recorded as unavailable. Project-local install: `UV_TOOL_DIR=.tools/env UV_TOOL_BIN_DIR=.tools/bin uv tool install duckdb-cli==2.0.1`, then `PATH="$PWD/.tools/bin:$PATH"`.
- Changing what `report.md` says needs a higher version in `Cargo.toml`: `check` renders the committed reports again and compares them when the version is the same.
- Check with `cargo test` and `cargo run -- check`.
- Titles, pages, the repository description and pull request titles and descriptions are read by people outside. They say in everyday developer words what the reader gets. Have a second model (Gemini) check each of them before it is published.
- Do not push, publish or create a remote without the owner's word.
