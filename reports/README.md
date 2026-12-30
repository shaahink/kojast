# Reports

Every file under `reports/`. **Current** means that it still holds; **historical** means that it was true or proposed on its date and is kept unchanged. What is built is in `docs/architecture.md`, what is decided in `docs/decisions.md`.

| Report | Date | Status | What it is |
|---|---|---|---|
| [Everything search open source alternative](<Everything search open source alternative.md>) | 2026-12-28 | Historical | Desk research on the existing tools and whether to build one |
| [Kojast user needs and scale](<Kojast user needs and scale.md>) | 2026-12-28 | Historical | Research on users, agents and sizes. Its 149 s for a plain walk is superseded: a median of 21.5 s (`Research before the build, 2026-12.md`, section 5d) |
| [Research before the build, 2026-12](<Research before the build, 2026-12.md>) | 2026-12-28 and 29 | Historical | Verdict on the existing tools, the shape of one machine's names, what users and agents say, a plain walk of a whole drive, reusable code, what was not known. Sections 1, 3, 5b to 5d, 6 and 7 of the old `docs/knowledge.md` |
| [Design proposal 2026-12-28](<Design proposal 2026-12-28.md>) | 2026-12-28 | Superseded by `docs/architecture.md` and `docs/decisions.md` | The first design, with the parts that are not built |
| [Verification proposal 2026-12-28](<Verification proposal 2026-12-28.md>) | 2026-12-28 | Superseded by `docs/verification.md` | The first plan for tests, measurements and budgets |
| [Cold review 2026-12-28](<Cold review 2026-12-28.md>) | 2026-12-28 | Historical | An independent critique of that design. It led to the scope of version one |
| [Engine comparison 2026-12-29](<Engine comparison 2026-12-29/>) | 2026-12-29 | Historical | The first engine beside Everything: `1 Brief.md`, `2 Review.md` (independent), `3 Response.md`. Its proposals became phase two; its figures are superseded by `bench/RESULTS.md` |
| [Design note, asking the running engine](<Design note, asking the running engine.md>) | 2026-12-29 | Current | The pipe, the socket and the protocol, as built (W16). Its first lines still say that it is not approved; the owner accepted it on 2026-12-29 (`docs/decisions.md`, K28) |
| [Compact index experiment](<Compact index experiment.md>) | 2026-12-29 | Current; its times superseded by the repeat in `bench/RESULTS.md`, "Before the records" | Blocks against base and delta (W17). The section 7 it cites is that of the design proposal |
| [Compact index experiment 2](<Compact index experiment 2.md>) | 2026-12-30 | Current | The blocks filled as a scan fills them, one buffer per block, Linux, ten million entries, non-Latin names, threads (W24a). Gate A's two numbers |
| [Design note, the blocks in the product](<Design note, the blocks in the product.md>) | 2026-12-30 | Current | How the compact index is built into the engine: the boundary, snapshots, packing, and what Gate A reads (W24). Its decisions are K60 to K83 in `docs/decisions.md` |
| [Security review 2026-12-30](<Security review 2026-12-30.md>) | 2026-12-30 | Current | An independent reading of the 25 `unsafe` blocks and of the pipe and socket (W37). None unsound; its findings are S1 to S11 in `tracker/phase-3/findings.md` |
| [Cold review 2026-12-30, the product code](<Cold review 2026-12-30, the product code.md>) | 2026-12-30 | Current | An independent reading of everything phase three changed in `crates/kojast`, before the owner merges. No new way to a wrong answer said with confidence; seven findings, the gravest that one failed look at the root ends the engine |
| [Cold review 2026-12-30, the checks and the documents](<Cold review 2026-12-30, the checks and the documents.md>) | 2026-12-30 | Current | An independent reading of the gate, CI, the measuring, the records, the documents and the decisions the run made. The gate and the prototype's figures hold; twelve findings, most of them statements of the run that were wrong or missing, and a table of the decisions the owner should read first |
