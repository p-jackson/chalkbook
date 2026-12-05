# Research: e1RM and RPE load estimation

Resolves issue #4. Researched 2026-12-05.

**Question.** What are the standard ways to estimate a one-rep max (e1RM) from a
set (Epley, Brzycki, RPE/RIR charts such as RTS/Tuchscherer), and how accurate is
each by rep range? How do lifters set back-off loads from a top set? Should
myo-rep sets and to-failure sets that end in partial reps count towards e1RM and
volume?

Every claim cites a source from the [Sources](#sources) list as `[S#]`. Text
marked **Derived** is arithmetic I did on the cited numbers. Text marked
**Recommendation** is my synthesis for this app, not a finding from a source.

---

## TL;DR

- **Epley** `1RM = w × (1 + r/30)` and **Brzycki** `1RM = w / (1.0278 − 0.0278·r)`
  (≈ `w × 36 / (37 − r)`) are the standard rep-to-failure formulas. Neither came
  from a published study: Epley's is taken from a 1985 poundage chart and
  Brzycki's from a 1993 practitioner article [S1, S2, S12]. Both are meant for
  **fewer than 10 reps to failure** [S1, S3]. Between 2 and 10 reps they agree to
  within about 2% (**Derived**). Above 10 reps they drift apart: Brzycki's
  estimate goes to infinity as reps approach 37, while Epley's keeps growing in a
  straight line [S12].
- **Accuracy falls as reps rise.** A 5RM predicts 1RM better than a 10RM, and a
  10RM better than a 20RM [S3]. Equations that are accurate under 10 reps
  overestimate badly when sets run long [S4]. The same %1RM also gives different
  rep counts on different exercises: at 90% 1RM the average is about 4 reps on
  the bench press but about 9 on the leg press [S5].
- **RPE/RIR charts** turn "reps done + reps in reserve" into a %1RM. The
  Helms/Zourdos table [S6] (values below) is the best-sourced version, and its
  authors say it is "not an absolute conversion tool". Tuchscherer (RTS) himself
  advises against using his chart to estimate a max [S8, S9].
- **How accurate lifters' RIR calls are.** On average, lifters underestimate
  reps to failure by about 1 rep [S10]. Errors get bigger the further from
  failure the set stops and the more reps it has (> 12) [S10, S11]. Novices rate
  less accurately than experienced lifters [S6, S7].
- **Back-off sets** are set in one of two ways: (a) a fixed **load drop from the
  top set** (RTS "fatigue percent", where about 5% is typical), repeated until the
  top set's RPE comes back [S9]; or (b) **e1RM × chart %** for the back-off's
  target reps@RPE (a practitioner convention; I found no validation study). For
  adjusting load within a session, a researched rule is **±2% per 0.5 RPE** off
  target [S13].
- **Myo-reps.** Mini-sets should not feed e1RM: they are done after about 3–5
  breaths of rest, so the reps-to-%1RM relationship no longer holds. No
  peer-reviewed rule says how many "sets" a myo-rep cluster is worth. One trial
  found similar size and strength gains with about 30% less volume load than
  straight sets [S16].
- **Failure + partials.** Count only full-range reps (at RPE 10 / 0 RIR) for
  e1RM. Track partials separately. Their effect on muscle growth is mixed and
  calf-only so far [S17, S18].

---

## 1. Rep-based 1RM formulas

### 1.1 The formulas and where they come from

| Formula | Equation | Origin | Stated valid range |
|---|---|---|---|
| Epley (1985) | `1RM = w × (1 + 0.0333·r)` | "Poundage chart" in *Boyd Epley Workout*, Lincoln NE, 1985, p. 86 [S3]. Taken from the chart, with no documented empirical derivation [S12]. The same form appears as "Welday" in some tables [S4]. | < 10 reps [S3] |
| Brzycki (1993) | `1RM = w / (1.0278 − 0.0278·r)` | Practitioner article in JOPERD 64(1):88–90 [S1]. No sample reported [S3, S12]. | "only valid … when the number of reps-to-fatigue is less than 10" [S1] |
| Mayhew et al. (1992) | `%1RM = 52.2 + 41.9·e^(−0.055·r)` | 435 college students, bench press [S3, S12] | < 15 reps [S3] |
| Wathen (1994) | `%1RM = 48.8 + 53.8·e^(−0.075·r)` | Read off a chart [S4] | — |

In his own words, Brzycki sums up his method like this: someone who can do 10
reps at 75% of their max can find a 1RM by dividing their 10-rep weight by 0.75.
He adds that "if the reps exceed about 10, then the test becomes less accurate"
[S1]. He also says the reps must be done "using proper form" [S1].

**Implementation detail.** Applied literally, Epley gives `1.033·w` for a single
rep. Some implementations use `w × (1 + (r − 1)/30)` so that one rep returns
exactly `w` [S12]. Brzycki already returns `w` at r = 1.

### 1.2 Comparing the formulas and charts (%1RM implied by r reps to failure)

**Derived** columns are computed from the formulas. The other columns are
copied from their sources.

| Reps to failure | Epley (r/30) **Derived** | Brzycki **Derived** | NSCA textbook table [S5] | Helms/Zourdos RPE 10 row [S6] | Circulated RTS chart RPE 10 row [S20] | RTS "Beginning RTS" 2014 RPE 10 row [S9] |
|---|---|---|---|---|---|---|
| 1 | 96.8 | 100.0 | 100 | 100 | 100 | 100 |
| 2 | 93.8 | 97.2 | 95 | 95 | 95.5 | 95 |
| 3 | 90.9 | 94.4 | 93 | 91 | 92.2 | 90 |
| 4 | 88.2 | 91.7 | 90 | 87 | 89.2 | 85 |
| 5 | 85.7 | 88.9 | 87 | 85 | 86.3 | 80 |
| 6 | 83.3 | 86.1 | 85 | 83 | 83.7 | 77 |
| 8 | 78.9 | 80.6 | 80 | 79 | 78.6 | 71 |
| 10 | 75.0 | 75.0 | 75 | — | 73.9 | 66 |
| 12 | 71.4 | 69.4 | 67 | — | — | 62 |
| 20 | 60.0 | 47.2 | — | — | — | — |
| 30 | 50.0 | 19.4 | — | — | — | — |

What the table shows:

- Between 2 and 10 reps, Epley, Brzycki, the NSCA table, Helms/Zourdos and the
  circulated RTS chart mostly agree to within about 2–3 percentage points. The
  2014 RTS handout is much more conservative: it puts 5 reps at 80%, against
  85–89% in the others [S9].
- Above about 12 reps Brzycki falls apart: 30 reps would mean 19% of 1RM.
  Epley's estimate keeps rising in a straight line [S12].
- The NSCA table understates how many reps people can actually do at moderate
  loads. In Nuzzo et al.'s meta-regression of 952 tests from 269 studies, 70%
  1RM gave about 15 reps on average, not the textbook's 11. Leg press gave about
  9 reps at 90%, 13 at 80% and 19 at 70% [S5].

### 1.3 Accuracy by rep range (empirical)

- **Reynolds, Gordon & Robergs 2006** (n = 70, ages 18–69, chest press and leg
  press). The 5RM gave the most accurate 1RM prediction, and accuracy got worse
  at 10RM and 20RM. For chest press, the cross-validation SEE was 1.8 kg at 5RM,
  3.6 kg at 10RM and 4.8 kg at 20RM. For leg press it was 13.5, 23.8 and
  33.1 kg. The authors' conclusion: "no more than 10 repetitions should be used
  in linear equations". Applied to the leg press, Epley had the smallest mean
  residuals with a slight tendency to overestimate, while Brzycki, Lander and
  O'Connor underestimated. Every equation was less accurate from 10RM data than
  from 5RM data. Prediction equations should be exercise-specific [S3].
- **Mayhew et al. 2008** (n = 103 untrained women, bench press). Across the full
  rep range (up to 30 reps), the linear equations overestimated badly: Brzycki
  by +26.7 ± 101.7% (ICC 0.24). With the data restricted to 10 reps or fewer,
  Brzycki's error was −2.0 ± 10.5%, and most equations "worked adequately"
  [S4].
- **LeSuer et al. 1997** (n = 67 untrained students; bench press, squat,
  deadlift; seven equations). Predicted and measured
  1RM were highly correlated (r > 0.95), but **every equation significantly
  underestimated the deadlift 1RM** [S12]. I could not obtain the original
  abstract, so this summary is second-hand.
- **Variation between people is large and grows with reps.** The between-person
  SD of reps to failure is about 2.5 reps at 80% 1RM and about 4.4 reps at 60%
  [S5]. Helms et al. give the example of 8 reps at 70% 1RM, where the SD is 1.2,
  so most lifters would report 2–4 RIR but some would report 1 or 5 [S6].
- **Large app dataset (preprint, not peer reviewed).** Marzagao (2026) looked at
  303,494 near-failure sets logged in a consumer app. A formula whose
  reps-to-1RM factor depends on `ln(w)` was 17–22% more internally consistent
  than Epley, Brzycki, Mayhew and Wathen [S12]. Treat this as suggestive only.

## 2. RPE / RIR-based estimation

### 2.1 The scale

Zourdos et al. (2016) brought the RIR-based RPE scale into the research
literature: **10 = maximum effort (0 RIR), 9 = 1 rep left, 8 = 2, 7 = 3,
5–6 = 4–6 reps left**, 3–4 = light effort, 1–2 = little to no effort [S6, S7].
Helms et al. note that this kind of scale "was originally created in 'The
Reactive Training Systems Manual' in 2008" [S6].

**Disagreement.** Tuchscherer's original wording is looser: RPE 8 means "too
heavy to maintain fast bar speed but isn't a struggle; **2–4 reps left**" [S8].
The research scale pins each point to exactly 1 RIR, and the circulated RTS
chart uses half-RPE steps [S6, S20]. Store RPE in 0.5 steps and convert with
**RIR = 10 − RPE**. That is the research convention [S7].

### 2.2 The Helms/Zourdos RPE → %1RM table (best-sourced values)

Helms, Cronin, Storey & Zourdos 2016, *Strength Cond J* 38(4):42–49, Table 2
[S6]. Each cell is %1RM for that many reps at that RPE.

| RPE \ reps | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| **10** | 100 | 95.0 | 91.0 | 87.0 | 85.0 | 83.0 | 81.0 | 79.0 |
| **9.5** | 97.0 | 93.0 | 89.0 | 86.0 | 84.0 | 82.0 | 80.0 | 77.5 |
| **9** | 95.0 | 91.0 | 87.0 | 85.0 | 83.0 | 81.0 | 79.0 | 76.0 |
| **8.5** | 93.0 | 89.0 | 86.0 | 84.0 | 82.0 | 80.0 | 77.5 | 74.5 |
| **8** | 91.0 | 87.0 | 85.0 | 83.0 | 81.0 | 79.0 | 76.0 | 73.0 |
| **7.5** | 89.0 | 86.0 | 84.0 | 82.0 | 80.0 | 77.5 | 74.5 | 71.5 |
| **7** | 87.0 | 85.0 | 83.0 | 81.0 | 79.0 | 76.0 | 73.0 | 70.0 |

Caveats the authors attach to this table [S6]:

- Only three cells are anchored on measurements: the mean RPE that
  **experienced back squatters** in Zourdos et al. gave to singles at 100% and
  about 90% 1RM, and to 8 reps at 70% 1RM. Every other cell is an estimate.
- The relationship "may change with machine-based, single-joint, or upper-body
  exercises".
- The table "should not be viewed as an absolute conversion tool" because people
  differ and strength varies from day to day.

The table is built on one rule: **%1RM depends only on reps + RIR**. For
example, 2@10, 1@9 and 3@9.5 all sit around 93–95%. That is why it extends
naturally into a single "effective reps to failure" function (**Derived**).

### 2.3 The circulated RTS chart and the 2014 RTS handout

- The widely copied "Tuchscherer chart" covers reps 1–10 at RPE 6.5–10. Its
  RPE 10 row is 100 / 95.5 / 92.2 / 89.2 / 86.3 / 83.7 / 81.1 / 78.6 / 76.2 /
  73.9, and each 0.5 RPE shifts the row by half a rep (RPE 9.5 × 1 = 97.8%,
  RPE 9 × 1 = 95.5%, and so on) [S20]. **I could not find this chart on an RTS
  page.** The copy cited is from a third party (FitnessVolt), so treat its
  provenance as unverified.
- RTS's own 2014 "Beginning RTS" handout prints a **different, coarser chart**
  (whole RPE 7–10 only): for example 3@9 = 85% and 5@10 = 80% [S9]. It warns:
  "some will want to in turn estimate their 1 rep max using this chart. I
  strongly recommend you don't do that" [S9]. Tuchscherer's 2008 manual says the
  same thing, that the chart "should only be used as a guide, not to attempt to
  derive a max" [S8].

**Disagreement.** For 3 reps at RPE 9, the circulated RTS chart gives 89.2%,
Helms/Zourdos gives 87%, and the 2014 RTS handout gives 85%. For 140 kg × 3 @ 9
that works out to e1RMs of 157, 161 and 165 kg (**Derived**). The source you
pick changes the e1RM by about ±3%.

### 2.4 How accurate RIR self-ratings are

- **Meta-analysis** (Halperin et al. 2022, 12 studies, 414 participants): people
  underpredicted reps to failure by **0.95 reps** on average (95% CI
  0.17–1.73), with very high heterogeneity. Predictions were more accurate
  closer to failure, in sets of **≤ 12 reps** (sets above 12 reps had a much
  larger error slope), and slightly better in later sets. Training status and
  upper- versus lower-body exercise made little difference [S10].
- **Inside a 70% 1RM squat set** of about 16 reps, the mean error was **2.05
  reps at a called RPE 9**, 3.65 at RPE 7 and 5.15 at RPE 5. More reps per set
  predicted more error at RPE 5 and 7 [S11].
- **Experience.** At a true 1RM, experienced squatters rated 9.80 ± 0.18 and
  novices 8.96 ± 0.43 [S7]. Helms et al. advise that novices "likely not base
  training intensity or progression solely on the RIR-based scale until
  increased accuracy is achieved" [S6].
- **Usable range.** Ratings are most useful at RPE 7–10. Below about RPE 5 there
  is no RIR anchor [S6].

**Derived.** A 1-rep RIR error at 5 reps moves the chart value by about 2% of
1RM, so it moves e1RM by about 2%. RPE-based e1RM is therefore only as good as
the lifter's RIR call, and it is most trustworthy from sets of **≤ ~10 reps
rated RPE ≥ 7–8**.

## 3. Back-off sets from a top set

1. **Load drop ("fatigue percent"), RTS.** Work up to the top set, take X% off
   that load, and keep doing sets of the same reps until the RPE climbs back to
   the top set's RPE. The total number of sets adjusts itself. In RTS's worked
   example, 405 × 3 @ 9 minus 5% gives about 385 × 3, repeated until a set hits
   @9. In another, 525 × 2 @ 9 minus 5% gives 500. "5% is fairly average" [S9].
   You can get there by repeating the target weight, or by working down to it
   [S9].
2. **e1RM × chart %** (practitioner convention). Turn the top set into an e1RM
   with the chart (§2), then look up the chart % for the back-off's target
   reps@RPE. **Derived** example: 140 × 3 @ 9 → e1RM 157 kg (RTS chart) or
   161 kg (Helms table). A back-off of 5 @ 8 is then 81.1% or 81% → **127–130
   kg**. Epley with reps + RIR gives 128.6 kg. I found **no study validating
   how precise this is**, and both chart authors warn against treating the chart
   as exact [S6, S8, S9].
3. **Adjust from set to set by RPE (studied).** In Helms et al. 2018, the RPE
   group changed the next set's load by **2% for every 0.5 RPE** outside the
   target range, and treated each missed rep as one full RPE point. This matched
   or slightly beat fixed %1RM loading for strength over 8 weeks (small effect
   sizes, not statistically significant) [S13].

## 4. Special set types

### 4.1 Myo-reps (rest-pause)

- **The method** (coaching sources, not peer reviewed). An "activation" set of
  about 8–30 reps stopped at about 1–2 RIR. Then mini-sets of 3–5 reps with the
  same load after 3–5 breaths, or up to about 30 s, of rest. Stop when reps drop
  off or after about 5 mini-sets [S19]. Attributed to Borge Fagerli. I could not
  get hold of Fagerli's own write-up.
- **Outcome evidence.** Rest-pause matched traditional sets for strength and
  gave more thigh muscle growth over 6 weeks (n = 18) [S14]. With total volume
  equalised, rest-pause gave slightly more squat 1RM gain and the same muscle
  growth (n = 28) [S15]. In an 8-week myo-reps vs straight-sets trial (n = 22,
  chest), size and strength gains were the same, and the myo-rep group did
  **about 30% less volume load** in less time [S16].
- **Counting as volume.** There is no peer-reviewed conversion. StrengthLog
  says one myo-rep set "is considered to be 3 to 4 traditional sets" but adds
  that "there are no studies directly quantifying this relationship" [S19]. The
  closest research precedent for weighting sets is Pelland et al. 2025, who gave
  indirect sets a weight of 0.5 ("fractional") because that fit hypertrophy and
  strength outcomes best [S21]. Nobody has tested that weighting for mini-sets.
- **Counting for e1RM.** No source applies rep-to-1RM equations to mini-sets.
  Those equations and charts come from single continuous sets with full rest
  [S1, S3, S5]. Activation sets usually run past the ≤ 10-rep window where the
  equations are accurate [S1, S3, S4].

### 4.2 Sets to failure that end in partial reps

- The rep-based equations count **full reps "using proper form"** [S1]. A
  partial rep after the last full rep shows that failure was reached, so the set
  is **N full reps @ RPE 10 (0 RIR)** for e1RM purposes [S7].
- **Effect of partials on muscle growth (for volume tracking).** On the calf,
  adding past-failure partials in the lengthened position grew the muscle more
  than stopping at failure (9.6% vs 6.7%, n = 23 untrained) [S17]. A follow-up
  in trained lifters found initial partials and full ROM plus past-failure
  partials roughly equal ("anecdotal" evidence for any difference) [S18]. The
  evidence is limited to small calf studies.
- **Proximity to failure and volume.** Over a series of meta-regressions, muscle
  growth increased as sets were stopped closer to failure, while strength gains
  stayed about the same across a wide range of RIR [S22]. That supports counting
  a failure set as a full "hard set". It does not say how much extra the
  partials are worth.

## 5. Implications for the app (**Recommendation**)

1. **One e1RM function**: `e1RM = load / pct(reps + RIR)`, where
   `RIR = 10 − RPE`. If no RPE is logged, assume RIR = 0 only when the set type
   says failure; otherwise treat the estimate as uncertain. For `pct`, use Epley
   in the `(r − 1)/30` form so one rep returns the load, or the Helms/RTS chart.
   They differ by about 2% in the useful range (§1.2), so the choice matters less
   than using it consistently. Write the chosen curve up as an ADR.
2. **Which sets feed e1RM**: straight sets, top sets and back-off sets with full
   reps, `reps + RIR ≤ 10` (optionally up to 12), and RPE ≥ 7. Exclude myo-rep
   mini-sets. Exclude activation sets unless they meet the same limits. Count
   failure sets with partials as full reps @ 10 and leave the partials out. Sets
   outside these limits are better kept as "rep PRs" than turned into e1RMs.
3. **Showing e1RM**: round it (for example to 0.5 or 1 kg) and label it as an
   estimate ("≈"). Show the session's **best** e1RM per exercise and its trend,
   not one number per set. Day-to-day variation and RIR error (about ±1 rep ≈
   ±2–3%) make individual values noisy [S6, S10].
4. **Suggesting today's load**: for a target reps@RPE, offer
   `recent e1RM × pct(target reps + target RIR)`. For back-offs, offer both
   "top set − X%" (default 5%, after RTS) and "e1RM × chart %". In-session,
   nudge the next set's load by about 2% per 0.5 RPE off target [S9, S13].
5. **Volume**: volume load = Σ load × full reps (partials stored as their own
   field). Count each straight, top or back-off set as one hard set. Show a
   myo-rep cluster as its own set type and do not convert it to "N sets"
   automatically, because no evidence supports any particular number.

## Sources

- **S1** Brzycki M. Strength testing — predicting a one-rep max from reps-to-fatigue. *J Phys Educ Recreat Dance* 64(1):88–90, 1993. doi:10.1080/07303084.1993.10606684. Full text: <https://www.paulogentil.com/pdf/Strength%20Testing%E2%80%94Predicting%20a%20One-Rep%20Max%20from%20Reps-to-Fatigue.pdf>
- **S2** Epley B. Poundage chart. In: *Boyd Epley Workout*. Lincoln, NE: Body Enterprises; 1985, p. 86. Not available online. Cited via S3 and S12.
- **S3** Reynolds JM, Gordon TJ, Robergs RA. Prediction of one repetition maximum strength from multiple repetition maximum testing and anthropometry. *J Strength Cond Res* 20(3):584–592, 2006. <https://www.unm.edu/~rrobergs/478RMStrengthPrediction.pdf>
- **S4** Mayhew JL, Johnson BD, LaMonte MJ, Lauber D, Kemmler W. Accuracy of prediction equations for determining one repetition maximum bench press in women before and after resistance training. *J Strength Cond Res* 22(5):1570–1577, 2008. <https://www.unm.edu/~rrobergs/478PredictionAccuracy.pdf>
- **S5** Nuzzo JL, Pinto MD, Nosaka K, Steele J. Maximal number of repetitions at percentages of the one repetition maximum: a meta-regression and moderator analysis of sex, age, training status, and exercise. *Sports Med* 54(2):303–321, 2024. doi:10.1007/s40279-023-01937-7. <https://pmc.ncbi.nlm.nih.gov/articles/PMC10933212/> (Table 1 reproduces the NSCA *Essentials* textbook table: Sheppard & Triplett, "Program design for resistance training".)
- **S6** Helms ER, Cronin J, Storey A, Zourdos MC. Application of the repetitions in reserve-based rating of perceived exertion scale for resistance training. *Strength Cond J* 38(4):42–49, 2016. doi:10.1519/SSC.0000000000000218. Open access: <https://openrepository.aut.ac.nz/items/92cefeac-7c32-44f1-bfbc-f48f4a5dd8cf/full>
- **S7** Zourdos MC, Klemp A, Dolan C, et al. Novel resistance training-specific rating of perceived exertion scale measuring repetitions in reserve. *J Strength Cond Res* 30(1):267–275, 2016. doi:10.1519/JSC.0000000000001049. <https://pubmed.ncbi.nlm.nih.gov/26049792/>
- **S8** Tuchscherer M. *The Reactive Training Manual*, ch. 2 "Rate of Perceived Exertion" (2008), republished by EliteFTS. <https://www.elitefts.com/education/rate-of-perceived-exertion-rpe>
- **S9** Tuchscherer M. *Beginning RTS*. Reactive Training Systems, April 2014 (RTS-copyrighted handout; copy hosted at <https://pdfcoffee.com/beginning-rts--pdf-free.html>).
- **S10** Halperin I, Malleron T, Har-Nir I, et al. Accuracy in predicting repetitions to task failure in resistance exercise: a scoping review and exploratory meta-analysis. *Sports Med* 52(2):377–390, 2022. doi:10.1007/s40279-021-01559-x. <https://pubmed.ncbi.nlm.nih.gov/34542869/>
- **S11** Zourdos MC, Goldsmith JA, Helms ER, et al. Proximity to failure and total repetitions performed in a set influences accuracy of intraset repetitions in reserve-based rating of perceived exertion. *J Strength Cond Res* 35(Suppl 1):S158–S165, 2021. doi:10.1519/JSC.0000000000002995. <https://pubmed.ncbi.nlm.nih.gov/30747900/>
- **S12** Marzagao T. A weight-dependent 1RM prediction equation optimized on 303,494 near-failure sets across 388 exercises. arXiv:2603.17495, 2026 (**preprint, not peer reviewed**). Used for the provenance of Epley and Brzycki and for its summary of LeSuer et al. 1997 (*J Strength Cond Res* 11(4):211–213). <https://arxiv.org/abs/2603.17495>
- **S13** Helms ER, Byrnes RK, Cooke DM, et al. RPE vs. percentage 1RM loading in periodized programs matched for sets and repetitions. *Front Physiol* 9:247, 2018. doi:10.3389/fphys.2018.00247. <https://www.frontiersin.org/journals/physiology/articles/10.3389/fphys.2018.00247/full>
- **S14** Prestes J, Tibana RA, de Araujo Sousa E, et al. Strength and muscular adaptations after 6 weeks of rest-pause vs. traditional multiple-sets resistance training in trained subjects. *J Strength Cond Res* 33(Suppl 1):S113–S121, 2019. <https://pubmed.ncbi.nlm.nih.gov/28617715/>
- **S15** Enes A, Alves RC, Schoenfeld BJ, et al. Rest-pause and drop-set training elicit similar strength and hypertrophy adaptations compared with traditional sets in resistance-trained males. *Appl Physiol Nutr Metab* 46(11):1417–1424, 2021. <https://pubmed.ncbi.nlm.nih.gov/34260860/>
- **S16** Bradshaw JT, Sanzo K, Barakat C, et al. Similar strength and hypertrophic adaptations in less time? Myo-reps vs. traditional straight-sets in resistance-trained men. *J Strength Cond Res* 40(6):638–649, 2026. <https://pubmed.ncbi.nlm.nih.gov/42112925/>
- **S17** Larsen S, Swinton PA, Sandberg NØ, et al. Resistance training beyond momentary failure: the effects of past-failure partials on muscle hypertrophy in the gastrocnemius. *Front Psychol* 16:1494323, 2025. <https://pubmed.ncbi.nlm.nih.gov/39995432/>
- **S18** Larsen S, Sandberg NØ, Schoenfeld BJ, et al. Resistance training beyond momentary failure: past-failure partials versus initial partials on calf muscle hypertrophy among a resistance-trained cohort. *Eur J Sport Sci* 25(9):e70030, 2025. <https://pubmed.ncbi.nlm.nih.gov/40850937/>
- **S19** Abelsson A. Myo-Reps: what they are, how they work, and when to use them. StrengthLog, reviewed 2026-05-19 (**coaching source**). <https://www.strengthlog.com/myo-reps/>
- **S20** "Understanding the Tuchscherer RPE chart." FitnessVolt (**third-party reproduction**; not found on an RTS page). <https://fitnessvolt.com/rpe-training/guides/tuchscherer-chart-explained>
- **S21** Pelland JC, Remmert JF, Robinson ZP, Hinson SR, Zourdos MC. The resistance training dose response: meta-regressions exploring the effects of weekly volume and frequency on muscle hypertrophy and strength gains. *Sports Med* 56(2):481–505, 2026 (epub 2025). <https://pubmed.ncbi.nlm.nih.gov/41343037/>
- **S22** Robinson ZP, Pelland JC, Remmert JF, et al. Exploring the dose-response relationship between estimated resistance training proximity to failure, strength gain, and muscle hypertrophy: a series of meta-regressions. *Sports Med* 54(9):2209–2231, 2024. <https://pubmed.ncbi.nlm.nih.gov/38970765/>

## Open questions / not verified

- I could not read the original LeSuer et al. 1997 paper. Its findings are
  cited second-hand through S12.
- I could not find the detailed RTS chart (S20) or Fagerli's own myo-reps
  write-up on a first-party page.
- Day-to-day 1RM variability for trained lifters was not quantified here.
  S6 says it exists but gives no number.
