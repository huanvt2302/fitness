-- The animal that grows with training (specs/025-companion). The level is counted from the activities.
CREATE TABLE companion (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  -- The range of the BMI that was closest to normal.
  bmi_class TEXT,
  -- The last form that was looked at.
  seen_species TEXT,
  seen_stage INTEGER CHECK (seen_stage BETWEEN 1 AND 3)
);
