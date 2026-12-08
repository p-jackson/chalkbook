WITH starters (name, load_step_g) AS (
    VALUES
        ('Squat', 1250),
        ('Front Squat', 1250),
        ('Pause Squat', 1250),
        ('Pin Squat', 1250),
        ('Tempo Squat', 1250),
        ('Bench Press', 1250),
        ('Pause Bench Press', 1250),
        ('Close-Grip Bench Press', 1250),
        ('Incline Bench Press', 1250),
        ('Deadlift', 1250),
        ('Pause Deadlift', 1250),
        ('Romanian Deadlift', 1250),
        ('Overhead Press', 1250),
        ('Barbell Row', 1250),
        ('Hip Thrust', 1250),
        ('Dumbbell Bench Press', 2000),
        ('Dumbbell Shoulder Press', 2000),
        ('Dumbbell Row', 2000),
        ('Dumbbell Curl', 2000),
        ('Lateral Raise', 2000),
        ('Bulgarian Split Squat', 2000),
        ('Leg Press', 5000),
        ('Hack Squat', 5000),
        ('Leg Extension', 5000),
        ('Leg Curl', 5000),
        ('Calf Raise', 5000),
        ('Lat Pulldown', 5000),
        ('Cable Row', 5000),
        ('Triceps Pushdown', 5000),
        ('Pull-Up', NULL),
        ('Dip', NULL),
        ('Back Extension', NULL)
)
INSERT INTO exercises (user_id, name, load_step_g)
SELECT users.id, starters.name, starters.load_step_g
FROM users
CROSS JOIN starters
WHERE users.created_at < unixepoch('2026-12-07 10:28:00') * 1000
ON CONFLICT (user_id, name COLLATE NOCASE) DO UPDATE
SET load_step_g = excluded.load_step_g
WHERE exercises.load_step_g IS NULL;
