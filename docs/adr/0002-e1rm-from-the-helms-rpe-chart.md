# e1RM comes from the Helms RPE chart, and only for sets inside it

A set's e1RM is `Load / pct(reps, RPE)`, looked up in the Helms et al. 2016 RPE → %1RM table (Strength Cond J 38(4), Table 2: reps 1–8, RPE 7–10 in steps of 0.5). A set feeds e1RM only if it has a **Load**, an RPE, and reps and RPE that are both inside the table. Everything else (sets with no Load or no RPE, sets of 9+ reps, RPE 6–6.5) gets no e1RM and is compared on Load and reps only. e1RM is always worked out from stored sets, never stored, and is shown as a rounded estimate (≈).

## Considered Options

- **Epley with RIR** (`Load × (1 + (reps + 10 − RPE) / 30)`): continuous and works for any reps and RPE, within about 2% of the charts under 10 reps. Rejected because the user trains almost entirely inside the chart's range, and the chart is the better-sourced option there. The chart's limits act as the quality limit: high-rep and low-RPE sets, where estimates are least reliable, are left out rather than extrapolated.
- **No RPE (rep-only formulas)**: rejected. RPE is logged on nearly every set and a rep-only formula would treat 5 @ 7 the same as 5 @ 10.

## Consequences

- Someone who logs mostly 10+ rep sets, or no RPE, sees little or no e1RM. That's intended, not a bug.
- A **Backoff Set**'s planned percentage is a percentage of its reference set's e1RM, not of its Load (the user finds that easier to reason about). So a Backoff only gets a suggested Load when its reference set is inside the chart.
- The table's authors call it "not an absolute conversion tool". Show e1RM as an estimate and never as a tested max.
- Source values and caveats: `docs/research/e1rm-rpe.md` on the `research/e1rm-rpe` branch.
