# Training log

Recording what happened in the gym, and using that history to pick what to aim for next time.

## Language

### Exercises

**Exercise**:
A named movement in one user's own list, such as "Squat" or "Paused Squat". Each variation is a separate **Exercise** with its own history.
_Avoid_: Lift, movement, variation

**Load**:
The weight in kilograms for one set, recorded the way that set's **Exercise** is always recorded (for example, one dumbbell, or body weight plus belt). It is only ever compared with other sets of the same **Exercise**, and a set may have none.
_Avoid_: Weight, resistance

**Load Step**:
An **Exercise**'s usual jump between **Loads**, such as 1.25 kg for a barbell lift. It is a convenience for entering and rounding **Loads**, never a rule they must follow.
_Avoid_: Increment, plate step

### Plans

**Workout**:
A named, repeatable plan for a gym visit, such as "Powerlifting Focus Day 2", made of ordered **Planned Exercises**. It may point to the **Workout** that usually follows it, which may be itself.
_Avoid_: Routine, template, day, program

**Planned Exercise**:
One exercise in a **Workout**, at a position in its order, with the targets for that exercise.
_Avoid_: Slot, workout exercise

**Planned Set**:
One set a **Planned Exercise** prescribes: its set type and targets such as reps and RPE, but never a load.
_Avoid_: Target set, template set

**Program**:
Not a separate concept. A sequence of **Workouts** exists only as each **Workout**'s optional pointer to the next one.
_Avoid_: Cycle, block, mesocycle, periodisation

### Training

**Session**:
One dated occurrence of training. It may follow a **Workout**, copying its **Planned Exercises** when created, or be ad hoc. It can exist before it starts, and is finished once it has an end.
_Avoid_: Workout (for the performed thing), log, entry; and never "session" for being signed in

**Session Exercise**:
One exercise within a **Session**, at a position in its order, holding the sets actually done, which may be more or fewer than planned.
_Avoid_: Lift, performed exercise

**Set**:
One working set within a **Session Exercise**: what was actually done, alongside the targets it was copied from. Warm-ups aren't recorded.
_Avoid_: Entry, attempt

**Set Type**:
What kind of **Set** a **Set** or **Planned Set** is: **Straight**, **Backoff**, **Myo-rep** or **To Failure**. Each set has its own type, and a **Session Exercise** can mix them.
_Avoid_: Scheme, set style, technique

**Straight Set**:
A **Set** of reps at a **Load**, with an **RPE**. The plain case, including the heavy set that **Backoff Sets** work from.
_Avoid_: Top set, working set, normal set

**Backoff Set**:
A **Set** whose **Load** is planned as a percentage of the **e1RM** of the nearest earlier non-**Backoff** **Set** in the same **Session Exercise**.
_Avoid_: Back-down set, drop set

**Myo-rep Set**:
One **Set** made of an **Activation** followed by several **Mini-sets** at the same **Load**.
_Avoid_: Rest-pause set, cluster

**Activation**:
The first, long run of reps in a **Myo-rep Set**, which carries that set's **RPE**.
_Avoid_: Activation set (it isn't a separate **Set**)

**Mini-set**:
One of the short runs of reps after the **Activation** in a **Myo-rep Set**. Mini-sets have no **RPE** of their own.
_Avoid_: Myo set, mini set (as a separate **Set**)

**To Failure Set**:
A **Set** taken until no more full reps are possible, always at **RPE** 10, optionally followed by **Partial Reps**.
_Avoid_: AMRAP, failure set

**Partial Reps**:
Reps short of full range done at the end of a **To Failure Set**. They are recorded but never count as reps.
_Avoid_: Partials (as a rep count), lengthened partials

**RPE**:
How hard a **Set** was, from 6 to 10 in half steps, where 10 means no reps were left in reserve.
_Avoid_: Effort, intensity, RIR (as a separate value)

**e1RM**:
An estimate of the heaviest single an **Exercise** allows, worked out from one **Set**'s **Load**, reps and **RPE**. Only some sets have one.
_Avoid_: Max, 1RM (for the estimate), PR

**Extra Set**:
A set in a **Session Exercise** beyond the number of **Planned Sets** its **Planned Exercise** prescribes. Doing more sets than planned is one form of progression.
_Avoid_: Bonus set, additional set

### History

**Last Time**:
The most recent finished **Session Exercise** that followed the same **Planned Exercise**, or failing that, the most recent finished one of the same **Exercise** anywhere. It describes a whole **Session Exercise**, never a single **Set**.
_Avoid_: Previous, last session (for this specific thing)

**Best**:
For an **Exercise**, the heaviest **Load** done for at least a given number of full reps, and the highest **e1RM**, across all finished **Sessions**.
_Avoid_: PR, record, max

**Workload**:
The total amount of training done over a period, seen through measures such as time spent and volume. It describes training across **Sessions**, never a single **Set**.
_Avoid_: Load (for this), training load

**Volume Load**:
**Load** multiplied by full reps, added up over the **Sets** of one **Exercise**. A **Myo-rep Set** counts its **Activation** and **Mini-set** reps, and **Partial Reps** never count. Like **Load**, it is only ever compared within one **Exercise**.
_Avoid_: Tonnage, volume (on its own)

### Accounts

**Invite**:
A single-use code from the admin that lets one person sign up. It expires 14 days after it's made, and signing up is the only thing it's for.
_Avoid_: Invitation, referral

**Login**:
One browser's signed-in state for one user. It lasts 30 days from when it was last extended, is extended at most once a day while it's used, and ends early when that browser logs out or the user's password changes. The browser that changes the password gets a new one.
_Avoid_: Session (a **Session** is training)
