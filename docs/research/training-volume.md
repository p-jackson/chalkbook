# Research: quantifying training volume and Workload across Set Types

Resolves issue #19. Researched 2026-12-05.

**Question.** How do researchers and practitioners quantify resistance-training
volume (volume load, hard sets, effective reps), and how can it be counted
consistently across this app's Set Types (Straight, Backoff, Myo-rep with an
Activation plus Mini-sets, To Failure with Partial Reps) so that Workload can be
charted? Which workload-management metrics exist (session-RPE × duration,
acute:chronic workload ratio, monotony and strain, the Banister
fitness–fatigue model and its CTL/ATL/TSB and EWMA simplifications), and how
well are they supported for resistance training? Is a decaying cumulative
Workload defensible here, or are weekly totals the honest choice?

**Vocabulary.** Terms follow `GLOSSARY.md`. **Load** is only the kg of one Set.
**Workload** is total training over a period. **Volume load** (sets × reps ×
Load, also called tonnage) is the research term and is kept as-is.

Every claim cites a source from the [Sources](#sources) list as `[S#]`. Text
marked **Derived** is arithmetic I did on cited numbers. Text marked
**Recommendation** is my synthesis for this app, not a finding from a source.
Text marked **Coaching** flags an interpretation the app must not present as
advice (it never coaches).

---

## TL;DR

- **Hard sets are the best-supported volume measure for hypertrophy.** Counting
  sets taken to or near failure is "an adequate method to quantify training
  volume" for reps of roughly 6–20+ [S2]. Muscle growth rises with weekly sets
  in a graded dose-response [S1], with diminishing returns that are much
  stronger for strength than for size [S3]. All of this evidence counts sets
  **per muscle**; the app has no muscle taxonomy, so it can only count per
  Exercise or in total.
- **Volume load** (sets × reps × Load) is widely used and is useful *within one
  Exercise* [S5], but different volume measures give "substantially different
  values" once intensity changes [S4], and volume load tracks physiological
  stress inconsistently [S6]. Myo-rep training produced the same gains as
  straight sets with about 30% less volume load [S12]. ADR 0001 already limits
  it to a single Exercise.
- **Effective / stimulating reps** (only the last ~5 reps before failure count)
  is a hypothesis with weak direct evidence [S9]. Proximity to failure matters
  for hypertrophy in a graded, probably non-linear way [S7, S8], but no
  validated per-rep or per-RPE weighting exists.
- **RPE 6–10 in this app = about 0–4 RIR** [S10, S11], so every Set with a
  logged RPE already meets the usual "hard set" bar. There is no evidence-based
  way to weight volume by RPE, and lifters misjudge RIR by about 1 rep [S34].
- **Myo-rep Sets.** No peer-reviewed conversion to "N sets" exists. A coaching
  source says one is "3 to 4 traditional sets" and admits "there are no studies
  directly quantifying this" [S15]. **Partial Reps**: evidence is limited to two
  small calf studies with mixed results [S16, S17].
- **Session-RPE × duration** (Foster) is valid and reliable for resistance
  training [S18, S20, S22], but it needs a **whole-session CR-10 rating** the
  app does not collect. Per-set RIR-based RPE is a different scale. Duration in
  resistance training is mostly rest, and sRPE tracks work rate, not duration
  [S21].
- **ACWR, monotony and strain** come from team-sport and endurance injury and
  illness research [S19, S23]. ACWR has no causal support and is statistically
  flawed [S26, S27]. I found no resistance-training validation of any of them.
  Their "sweet spot"/"danger zone" thresholds are **Coaching**.
- **Decaying cumulative Workload (Banister / CTL–ATL–TSB / EWMA).** The maths
  is simple and well documented [S24, S25, S29, S30], but the decay constants
  are conventions (TrainingPeaks 42 d / 7 d [S30]; Williams 28 d / 7 d [S24]),
  fitted values vary widely between people [S31], and the only
  resistance-training fit is six elite weightlifters, fitted not predicted
  [S32]. Simulation says resistance-training fits need frequent, low-error
  (CV < ~4%) performance tests [S33].
- **Recommendation.** Chart **weekly hard sets** (total and per Exercise) as
  the primary Workload measure, with **weekly volume load per Exercise** and
  **weekly session time** as secondary plain totals. A decaying Workload line is
  defensible **only** as disclosed arithmetic smoothing of hard sets with one
  stated time constant: no "fitness", "fatigue", "form", ratio, or zones.
  Counting rules per Set Type are in §7.

---

## 1. Ways to quantify resistance-training volume

### 1.1 Volume load (tonnage)

- **Definition.** Volume load = repetitions × external load (kg), summed over
  sets [S4]. Scott et al. list volume load, along with set and session RPE, as
  the methods "shown to provide useful information regarding the actual
  training stimulus", while noting "there is not yet a consensus" on how to
  combine monitoring methods [S5].
- **Different measures disagree.** McBride et al. computed four volume measures
  (volume load, volume load including body mass, time under tension, total
  work) for a 4 × 10 @ 75%, 11 × 3 @ 90% and 8 × 6 jump-squat session. Each
  method "results in substantially different values when comparing various
  resistance exercise protocols involving different levels of intensity" [S4].
- **Weak link to physiological stress.** Across sessions at 55%, 70% and 85%
  1RM, volume load correlated trivially with the cortisol response (r = 0.01)
  and moderately with lactate (r = 0.42) [S6]. Volume load rose as %1RM fell,
  because lighter sessions allow more reps [S6].
- **Not equal to stimulus across set structures.** Myo-reps matched straight
  sets for size and strength with about 30% less volume load [S12].
- **App constraint.** Load is an uninterpreted per-Exercise number (ADR 0001),
  so volume load can only be compared or summed **within one Exercise**.

### 1.2 Hard sets (sets to or near failure)

- **Systematic review.** "The total number of sets to failure, or near to,
  seems to be an adequate method to quantify training volume when the
  repetition range lies between 6 and 20+ if all the other variables are kept
  constant" (14 RCTs, trained subjects) [S2].
- **Dose-response.** Each extra weekly set per muscle was associated with
  about +0.37% muscle growth; higher vs lower volume within studies differed by
  3.9% [S1]. A 67-study meta-regression found size and strength both increase
  with weekly sets, with diminishing returns that are "considerably more
  pronounced" for strength [S3].
- **Direct vs indirect sets.** Pelland et al. scored sets that only
  indirectly train the measured muscle as 0.5 ("fractional"), which fitted the
  data best [S3]. This needs a muscle-group mapping that the app does not have.
- **Practitioner use.** Nuckols: "tracking the number of hard sets per muscle
  is the most useful" volume tool, while stressing all are rough [S9].
- **What counts as "near failure".** The issue's "~0–4 RIR" is the common
  practitioner bar. On the RIR-based RPE scale, RPE 10 = 0 RIR, 9 = 1, 8 = 2,
  7 = 3, and 5–6 = about 4–6 RIR [S10, S11]. **Derived:** the app's RPE floor of
  6 sits at the edge of that band, so every Set with a logged RPE (6–10) is a
  hard set under the 0–4 RIR definition, with RPE 6 borderline.

### 1.3 Effective / stimulating reps

- **The idea.** Only the last ~5 reps before failure drive hypertrophy;
  popularised by Chris Beardsley, also written about by Fagerli, Krieger and
  Juneau [S9].
- **Evidence.** In eight studies comparing proximities to failure, the closer
  group grew significantly more three times and the farther group once; the
  "hard" version "has major problems", though getting reasonably close to
  failure is needed [S9]. Meta-analysis: training to momentary failure is not
  superior to non-failure, with evidence of a non-linear relationship [S8].
  Meta-regression: hypertrophy improves as sets end closer to failure, but
  strength gains are similar across a wide range of RIR; the analysis is
  exploratory because RIR was estimated from study descriptions [S7].
- **Practicality.** Effective reps depend on RIR, and lifters underpredict
  reps to failure by about 1 rep on average, with bigger errors far from
  failure and in long sets [S34].

### 1.4 Weighting by RPE, and low-RPE sets

- No source gives a validated RPE-to-volume weighting. The closest is the
  continuous RIR slope in [S7], which its authors call exploratory.
- Sets far from failure (≥ ~5 RIR) contribute less hypertrophy [S7, S9]. The
  app cannot record RPE below 6, so such sets would appear only as sets with no
  RPE.
- **Derived:** a 1-rep RIR error [S34] is a full RPE point, larger than the
  half-step resolution of the scale, so any RPE weighting would be weighting
  mostly noise at the 0.5 level.

## 2. Counting special Set Types

### 2.1 Myo-rep Sets (Activation + Mini-sets) and rest-pause

- **Method (coaching sources).** An Activation stopped around RPE 8 (about
  2 RIR), then Mini-sets of about 3–5 reps after a few breaths, until reps drop
  [S15, S35].
- **Outcomes.** Rest-pause matched traditional sets for strength and gave more
  thigh growth over 6 weeks [S13]; with volume equated, rest-pause gave similar
  hypertrophy and slightly more squat 1RM gain [S14]; myo-reps vs straight sets
  gave the same size and strength gains with about 30% less volume load in less
  time [S12].
- **Counting.** No peer-reviewed conversion exists. StrengthLog: "One myo-rep
  set is considered to be 3 to 4 traditional sets, depending on how hard you
  push it", followed by "there are no studies directly quantifying this
  relationship, so we're in speculation territory" [S15]. Barbell Medicine's
  guide does not give a set equivalence [S35].
- **Options.** (a) 1 Set (matches the glossary, where a Myo-rep Set *is* one
  Set); (b) 1 + number of Mini-sets (overcounts: Mini-sets are a few reps
  each); (c) a fixed multiplier such as 3 (unsupported). Only (a) and plain rep
  totals are free of invented constants.

### 2.2 To Failure Sets with Partial Reps

- To Failure Sets are 0 RIR (RPE 10) and are hard sets by any definition
  [S10, S2].
- Past-failure lengthened partials on the calf grew the muscle more than
  stopping at failure (9.6% vs 6.7%, n = 23 untrained) [S16]; in trained
  lifters a follow-up found no clear difference between partial strategies
  [S17]. No source gives a rule for counting partials as volume. The glossary
  already says they "never count as reps".

### 2.3 Backoff Sets

- No source treats back-off sets differently for volume. They are ordinary
  sets at a lower Load and count like Straight Sets if near failure [S2, S3].

## 3. Session-RPE × duration (Foster)

- **Method.** Session load = session RPE (CR-10, collected ~30 min after the
  session) × duration in minutes [S18, S20]. Validated against heart-rate
  methods in cycling and basketball [S18]; a review of 36 studies confirms
  validity and reliability across many sports [S22].
- **Resistance training.** Session RPE was higher for 1 × 4–5 @ 90% than for
  higher-rep, lighter sessions; ICC 0.88 [S20]. With matched tonnage, sRPE
  increases with intensity; in sets to failure, sRPE is similar regardless of
  intensity or rest; work rate (tonnage per minute) was the only variable that
  correlated with sRPE (r = 0.45); 15-min and 30-min ratings did not differ
  [S21]. sRPE correlated with volume load (r = 0.55) [S6].
- **App constraints.** The app records per-set RIR-based RPE (6–10), not a
  whole-session CR-10 rating, so Foster's method cannot be computed. **Derived:**
  in resistance training most session time is rest between sets, so session
  duration alone mostly measures rest, not work; [S21] found sRPE does not
  scale with rest.

## 4. Acute:chronic workload ratio, monotony and strain

- **ACWR.** Acute (about 1 week) over chronic (rolling 3–6 weeks) Workload;
  Gabbett proposed 0.8–1.3 as a "sweet spot" and ≥ 1.5 as a "danger zone" for
  injury, from team-sport data (cricket, rugby league, soccer, Australian
  football), cautioning that applying it to individual sports "should be
  performed with caution" [S23].
- **Critique.** "There is no evidence supporting the use of ACWR in
  training-load-management systems or for training recommendations aimed at
  reducing injury risk"; it is an inaccurate ratio that "adds noise and creates
  statistical artifacts" [S26]. Including the acute week inside the chronic
  window causes spurious correlation [S27].
- **Resistance training.** I found no study validating ACWR for resistance
  training or strength sports. Gabbett reports that strength and power
  training loads in rugby league related to injury, but not via ACWR [S23].
- **Monotony and strain** (Foster 1998). Monotony = daily mean ÷ SD of daily
  load over a week; strain = weekly load × monotony; inputs are sRPE × duration
  [S19]. Illnesses in 25 athletes clustered when individuals exceeded
  "individually identifiable" thresholds, mostly of strain [S19]. I found no
  resistance-training validation. **Derived:** with rest days counted as 0, a
  lifter on a fixed 3–4 day split has a monotony set mostly by the split, not
  by how hard the sessions are.
- **Coaching flag.** "Sweet spot", "danger zone", "injury risk" and any
  monotony or strain thresholds are advice and must not appear in the app.

## 5. Decaying cumulative Workload

### 5.1 Banister impulse-response (fitness–fatigue) model

- **Model.** Each day's training impulse adds to a "fitness" and a "fatigue"
  component that each decay exponentially with their own time constant;
  modelled performance = baseline + k₁·fitness − k₂·fatigue [S29, S32].
  First proposed by Banister et al. in 1975 [S28, via S29, S30].
- **Fitted constants vary widely.** For nine elite swimmers, R² = 0.79 but
  the 95% CIs were wide: fitness τ = 38 (17–59) days, fatigue τ = 19 (6–32)
  days, and some parameters were so correlated that "their interpretation
  [is] worthless" [S31]. Coggan notes the model is "purely descriptive", has
  no performance ceiling, needs many performance measurements to fit, and is
  "overparameterized" at low loads [S30].
- **Resistance training.** Busso et al. fitted it to a year of training in six
  elite weightlifters; predicted and actual performance correlated, and
  fitness tracked testosterone, but "the fatigue index remains to be
  clarified" [S32]. The model was fitted to the whole data set, not tested on
  held-out data [S32]. A simulation of resistance training found that
  measurement with CV > ≈ 4% "will not provide satisfactory results", worse
  with infrequent testing [S33]. The app has no regular performance tests
  (e1RM is noisy and only some Sets have one, ADR 0002).

### 5.2 TrainingPeaks CTL / ATL / TSB

- CTL ("fitness") and ATL ("fatigue") are "exponentially-weighted moving
  averages of daily TSS" with default time constants of 42 and 7 days;
  TSB ("form") = CTL − ATL [S30]. This simplifies Banister by dropping the
  gain factors [S30]. TSS is a cycling power-based score; there is no
  resistance-training equivalent.
- **Derived:** with a time constant τ, a day's contribution halves every
  τ·ln 2 days: about 29 days for τ = 42 and about 5 days for τ = 7.
- **Coaching flag.** Calling the lines "fitness", "fatigue" or "form", and
  TrainingPeaks' suggested TSB ranges, are interpretations, not arithmetic.

### 5.3 EWMA acute and chronic Workload (Williams 2017)

- **Formula.** EWMA_today = Workload_today × λ + (1 − λ) × EWMA_yesterday,
  with λ = 2 / (N + 1); N is "generally 7 and 28 days" for acute and chronic
  [S24, restated in S25]. **Derived:** because it is a daily recursion, it
  must be updated every calendar day, with rest days entered as 0. Williams
  et al. argue this reflects the decaying effect of training
  better than rolling averages [S24].
- **Derived:** N = 7 gives λ = 0.25 (half-life ≈ 2.4 days); N = 28 gives
  λ ≈ 0.069 (half-life ≈ 9.7 days). These are much shorter than TrainingPeaks'
  τ = 7 / 42 even though the labels look similar, which shows how arbitrary
  the windows are.
- **Evidence.** The 7/28 windows are conventions from team-sport injury work
  [S23, S24]; the ratio built from them inherits the ACWR critiques [S26, S27].
  I found no resistance-training study that picks or validates a decay
  constant.

### 5.4 Which input could feed a decaying Workload in this app

| Input | Comparable across Exercises? | Evidence as Workload proxy | Available in app |
|---|---|---|---|
| Hard sets | Yes (a set is a set) | Best for hypertrophy, per muscle [S1–S3] | Yes |
| Volume load | **No** (ADR 0001) | Mixed [S4, S6, S12] | Per Exercise only |
| Session duration | Yes | Mostly rest time [S21] | Yes (start/end) |
| sRPE × duration | Yes | Valid for RT [S20, S22] | **No** (no session rating) |

**Derived:** hard sets are the only input that is both summable across
Exercises and recorded today.

## 6. App constraints recap

- Load is per-Exercise and uninterpreted (ADR 0001): no cross-Exercise
  tonnage.
- No muscle taxonomy: no per-muscle sets, no fractional indirect sets [S3].
- RPE per set, 6–10 in half steps; Mini-sets and Partial Reps have no RPE of
  their own (glossary).
- Session start and end times exist; no session RPE.
- The app never coaches: no targets, ranges, zones or risk labels.

## 7. Recommendation for the app (**Recommendation**)

1. **Primary chart: weekly hard sets.** Show the total per week and a
   per-Exercise breakdown. It is the best-supported volume measure [S1–S3], it
   is summable across Exercises, and it is easy to explain. Label it as sets,
   not as a stimulus or score.
2. **Secondary: weekly volume load per Exercise** (Σ Load × full reps), never
   summed across Exercises (ADR 0001). **Weekly session time** (Σ end − start)
   as a plain total, without multiplying it by anything.
3. **Counting rule per Set Type** (hard sets / reps for volume load):
   - **Straight:** 1 hard set; volume load = Load × reps.
   - **Backoff:** same as Straight.
   - **Myo-rep:** **1 hard set** for the whole Set (Activation + Mini-sets),
     because the glossary defines it as one Set and no conversion is evidenced
     [S15]; volume load = Load × (Activation reps + all Mini-set reps). Show
     Mini-set count beside it, not as extra sets.
   - **To Failure:** 1 hard set; volume load = Load × full reps only.
     **Partial Reps** are shown as their own count and never added to reps or
     volume load [S16, S17].
   - **RPE:** no weighting [S7, S34]. Count every Set; optionally colour the
     bars by RPE band (6–7, 7.5–8.5, 9–10) as plain description. Sets with no
     RPE still count as Sets (they were logged as working sets; warm-ups aren't
     recorded) and can be shown as their own band.
4. **Decaying Workload.** Weekly totals are the honest default. A single
   decaying line is defensible **only as smoothing**: an EWMA of daily hard
   sets with one disclosed time constant (state the half-life in the UI).
   Do **not** show two lines labelled fitness/fatigue, their difference
   ("form"), an acute:chronic ratio, monotony/strain, or any zone or threshold:
   none is validated for resistance training [S26, S31–S33], and each turns
   arithmetic into advice. If added, pick the constant in an ADR and call it a
   convention.
5. **Not now:** session-RPE × duration would need a new whole-session CR-10
   input [S18, S20]; per-muscle sets would need a muscle taxonomy [S3].

## Sources

- **S1** Schoenfeld BJ, Ogborn D, Krieger JW. Dose-response relationship between weekly resistance training volume and increases in muscle mass: a systematic review and meta-analysis. *J Sports Sci* 35(11):1073–1082, 2017. doi:10.1080/02640414.2016.1210197. <https://pubmed.ncbi.nlm.nih.gov/27433992/>
- **S2** Baz-Valle E, Fontes-Villalba M, Santos-Concejero J. Total number of sets as a training volume quantification method for muscle hypertrophy: a systematic review. *J Strength Cond Res* 35(3):870–878, 2021. doi:10.1519/JSC.0000000000002776. <https://pubmed.ncbi.nlm.nih.gov/30063555/>
- **S3** Pelland JC, Remmert JF, Robinson ZP, Hinson SR, Zourdos MC. The resistance training dose response: meta-regressions exploring the effects of weekly volume and frequency on muscle hypertrophy and strength gains. *Sports Med* 56(2):481–505, 2026. doi:10.1007/s40279-025-02344-w. <https://pubmed.ncbi.nlm.nih.gov/41343037/>
- **S4** McBride JM, McCaulley GO, Cormie P, Nuzzo JL, Cavill MJ, Triplett NT. Comparison of methods to quantify volume during resistance exercise. *J Strength Cond Res* 23(1):106–110, 2009. doi:10.1519/JSC.0b013e31818efdfe. <https://pubmed.ncbi.nlm.nih.gov/19130641/>
- **S5** Scott BR, Duthie GM, Thornton HR, Dascombe BJ. Training monitoring for resistance exercise: theory and applications. *Sports Med* 46(5):687–698, 2016. doi:10.1007/s40279-015-0454-0. <https://pubmed.ncbi.nlm.nih.gov/26780346/>
- **S6** Genner KM, Weston M. A comparison of workload quantification methods in relation to physiological responses to resistance exercise. *J Strength Cond Res* 28(9):2621–2627, 2014. doi:10.1519/JSC.0000000000000432. <https://pubmed.ncbi.nlm.nih.gov/24552797/>
- **S7** Robinson ZP, Pelland JC, Remmert JF, et al. Exploring the dose-response relationship between estimated resistance training proximity to failure, strength gain, and muscle hypertrophy: a series of meta-regressions. *Sports Med* 54(9):2209–2231, 2024. doi:10.1007/s40279-024-02069-2. <https://pubmed.ncbi.nlm.nih.gov/38970765/>
- **S8** Refalo MC, Helms ER, Trexler ET, Hamilton DL, Fyfe JJ. Influence of resistance training proximity-to-failure on skeletal muscle hypertrophy: a systematic review with meta-analysis. *Sports Med* 53(3):649–665, 2023. doi:10.1007/s40279-022-01784-y. <https://pmc.ncbi.nlm.nih.gov/articles/PMC9935748/>
- **S9** Nuckols G. The evidence is lacking for "effective reps". Stronger By Science, 2019, addendum 2020 (**practitioner source**). <https://www.strongerbyscience.com/?p=49459>
- **S10** Helms ER, Cronin J, Storey A, Zourdos MC. Application of the repetitions in reserve-based rating of perceived exertion scale for resistance training. *Strength Cond J* 38(4):42–49, 2016. doi:10.1519/SSC.0000000000000218. <https://openrepository.aut.ac.nz/items/92cefeac-7c32-44f1-bfbc-f48f4a5dd8cf/full>
- **S11** Zourdos MC, Klemp A, Dolan C, et al. Novel resistance training-specific rating of perceived exertion scale measuring repetitions in reserve. *J Strength Cond Res* 30(1):267–275, 2016. doi:10.1519/JSC.0000000000001049. <https://pubmed.ncbi.nlm.nih.gov/26049792/>
- **S12** Bradshaw JT, Sanzo K, Barakat C, et al. Similar strength and hypertrophic adaptations in less time? Myo-reps vs. traditional straight-sets in resistance-trained men. *J Strength Cond Res* 40(6):638–649, 2026. <https://pubmed.ncbi.nlm.nih.gov/42112925/>
- **S13** Prestes J, Tibana RA, de Araujo Sousa E, et al. Strength and muscular adaptations after 6 weeks of rest-pause vs. traditional multiple-sets resistance training in trained subjects. *J Strength Cond Res* 33(Suppl 1):S113–S121, 2019. <https://pubmed.ncbi.nlm.nih.gov/28617715/>
- **S14** Enes A, Alves RC, Schoenfeld BJ, et al. Rest-pause and drop-set training elicit similar strength and hypertrophy adaptations compared with traditional sets in resistance-trained males. *Appl Physiol Nutr Metab* 46(11):1417–1424, 2021. <https://pubmed.ncbi.nlm.nih.gov/34260860/>
- **S15** Abelsson A. Myo-Reps: what they are, how they work, and when to use them. StrengthLog, reviewed 2026-05-19 (**coaching source**). <https://www.strengthlog.com/myo-reps/>
- **S16** Larsen S, Swinton PA, Sandberg NØ, et al. Resistance training beyond momentary failure: the effects of past-failure partials on muscle hypertrophy in the gastrocnemius. *Front Psychol* 16:1494323, 2025. <https://pubmed.ncbi.nlm.nih.gov/39995432/>
- **S17** Larsen S, Sandberg NØ, Schoenfeld BJ, et al. Resistance training beyond momentary failure: past-failure partials versus initial partials on calf muscle hypertrophy among a resistance-trained cohort. *Eur J Sport Sci* 25(9):e70030, 2025. <https://pubmed.ncbi.nlm.nih.gov/40850937/>
- **S18** Foster C, Florhaug JA, Franklin J, et al. A new approach to monitoring exercise training. *J Strength Cond Res* 15(1):109–115, 2001. <https://pubmed.ncbi.nlm.nih.gov/11708692/>
- **S19** Foster C. Monitoring training in athletes with reference to overtraining syndrome. *Med Sci Sports Exerc* 30(7):1164–1168, 1998. doi:10.1097/00005768-199807000-00023. <https://pubmed.ncbi.nlm.nih.gov/9662690/>
- **S20** Day ML, McGuigan MR, Brice G, Foster C. Monitoring exercise intensity during resistance training using the session RPE scale. *J Strength Cond Res* 18(2):353–358, 2004. doi:10.1519/R-13113.1. <https://pubmed.ncbi.nlm.nih.gov/15142026/>
- **S21** Hiscock DJ, Dawson B, Peeling P. Perceived exertion responses to changing resistance training programming variables. *J Strength Cond Res* 29(6):1564–1569, 2015. doi:10.1519/JSC.0000000000000775. <https://pubmed.ncbi.nlm.nih.gov/25436635/>
- **S22** Haddad M, Stylianides G, Djaoui L, Dellal A, Chamari K. Session-RPE method for training load monitoring: validity, ecological usefulness, and influencing factors. *Front Neurosci* 11:612, 2017. doi:10.3389/fnins.2017.00612. <https://pmc.ncbi.nlm.nih.gov/articles/PMC5673663/>
- **S23** Gabbett TJ. The training-injury prevention paradox: should athletes be training smarter and harder? *Br J Sports Med* 50(5):273–280, 2016. doi:10.1136/bjsports-2015-095788. <https://pmc.ncbi.nlm.nih.gov/articles/PMC4789704/>
- **S24** Williams S, West S, Cross MJ, Stokes KA. Better way to determine the acute:chronic workload ratio? *Br J Sports Med* 51(3):209–210, 2017. doi:10.1136/bjsports-2016-096589. <https://pubmed.ncbi.nlm.nih.gov/27650255/> (full text not accessible; formula and N values taken from S25.)
- **S25** Moussa I, Leroy A, Sauliere G, et al. Robust Exponential Decreasing Index (REDI): adaptive and robust method for computing cumulated workload. *BMJ Open Sport Exerc Med* 5(1):e000573, 2019. <https://pmc.ncbi.nlm.nih.gov/articles/PMC6863659/>
- **S26** Impellizzeri FM, Tenan MS, Kempton T, Novak A, Coutts AJ. Acute:chronic workload ratio: conceptual issues and fundamental pitfalls. *Int J Sports Physiol Perform* 15(6):907–913, 2020. doi:10.1123/ijspp.2019-0864. <https://pubmed.ncbi.nlm.nih.gov/32502973/>
- **S27** Lolli L, Batterham AM, Hawkins R, et al. Mathematical coupling causes spurious correlation within the conventional acute-to-chronic workload ratio calculations. *Br J Sports Med* 53(15):921–922, 2019. doi:10.1136/bjsports-2017-098110. <https://pubmed.ncbi.nlm.nih.gov/29101104/> (letter; claim taken from its title, full text not read.)
- **S28** Banister EW, Calvert TW, Savage MV, Bach T. A systems model of training for athletic performance. *Aust J Sports Med* 7:57–61, 1975 (details as commonly cited). Not available online; cited via S29 and S30.
- **S29** Clarke DC, Skiba PF. Rationale and resources for teaching the mathematical modeling of athletic training and performance. *Adv Physiol Educ* 37(2):134–152, 2013. doi:10.1152/advan.00078.2011. <https://pubmed.ncbi.nlm.nih.gov/23728131/> (abstract read; full text blocked.)
- **S30** Coggan A. The science of the Performance Manager. TrainingPeaks, 2022, updated 2023 (**first-party product documentation**). <https://www.trainingpeaks.com/learn/articles/the-science-of-the-performance-manager/>
- **S31** Hellard P, Avalos M, Lacoste L, et al. Assessing the limitations of the Banister model in monitoring training. *J Sports Sci* 24(5):509–520, 2006. doi:10.1080/02640410500244697. <https://pmc.ncbi.nlm.nih.gov/articles/PMC1974899/>
- **S32** Busso T, Häkkinen K, Pakarinen A, et al. A systems model of training responses and its relationship to hormonal responses in elite weight-lifters. *Eur J Appl Physiol Occup Physiol* 61(1–2):48–54, 1990. doi:10.1007/BF00236693. <https://pubmed.ncbi.nlm.nih.gov/2289497/>
- **S33** Stephens Hemingway BH, Burgess KE, Elyan E, Swinton PA. The effects of measurement error and testing frequency on the fitness-fatigue model applied to resistance training: a simulation approach. *Int J Sports Sci Coach* 15(1):60–71, 2020. doi:10.1177/1747954119887721. <https://rgu-repository.worktribe.com/output/682069>
- **S34** Halperin I, Malleron T, Har-Nir I, et al. Accuracy in predicting repetitions to task failure in resistance exercise: a scoping review and exploratory meta-analysis. *Sports Med* 52(2):377–390, 2022. doi:10.1007/s40279-021-01559-x. <https://pubmed.ncbi.nlm.nih.gov/34542869/>
- **S35** Lutz L. Myo-Reps. Barbell Medicine, updated 2025-02-26 (**coaching source**). <https://www.barbellmedicine.com/blog/myo-reps/>

## Open questions / not verified

- Full texts of Williams 2017 [S24], Lolli 2019 [S27], Clarke & Skiba [S29]
  and Banister 1975 [S28] were not accessible; their content is taken from
  abstracts or restatements as noted.
- Fagerli's own myo-reps write-up was not found on a first-party page, so no
  originator's counting rule is cited.
- I found no resistance-training study that validates ACWR, monotony/strain,
  or any particular decay constant for a cumulative Workload.
- The 0–4 RIR "hard set" boundary is practitioner convention; S2 says only
  "to failure, or near to".
