# A Load is an uninterpreted number; Exercises have no equipment or load kind

A set's **Load** is one optional number in kg, entered by the user's own consistent habit for that **Exercise** (a single dumbbell; body weight plus belt, weighed on the day; the number on a machine stack). The app never interprets it: every comparison, "best" and e1RM stays within a single Exercise, so the habit only has to be consistent, not universal. An optional per-Exercise **Load Step** makes entry easy without reintroducing a type.

## Considered Options

- **Load kinds on Exercise** (external / per-hand / bodyweight with signed added-or-assisted load): rejected. Nothing in v1 behaves differently per kind once comparisons are per-Exercise, and the user weighs in before bodyweight work, so entering the total is natural.
- **Body weight on the Session, added load on the set**: rejected. It brings body weight tracking (out of scope) back in and needs a per-Exercise "includes body weight" flag, which is a load kind by another name.

## Consequences

- Cross-Exercise load comparisons (e.g. dumbbell vs barbell bench) are meaningless and must not be built on this data without first adding a kind.
- "Best" on bodyweight exercises partly tracks body-weight changes.
