import type {
  ActivityType,
  CoachEquipment,
  CoachGoal,
  CoachLevel,
  MuscleGroup,
  PersonalProfile,
  PersonalStep,
  Sex,
} from '../../lib/ipc';
import { readNumber, readThousands, writeThousands } from '../../lib/values';

const text = (value: number | null) => (value === null ? '' : String(value));

/** What the inputs hold. Numbers are texts until a step is saved. */
export type PersonalForm = {
  goals: CoachGoal[];
  level: CoachLevel[];
  sex: Sex[];
  age: string;
  height: string;
  weight: string;
  muscles: MuscleGroup[];
  activities: ActivityType[];
  equipment: CoachEquipment[];
  minutes: string;
  weekdays: number[];
  time: string;
  reminder: string[];
};

export const read = (of: PersonalProfile): PersonalForm => ({
  goals: of.goals,
  level: of.level ? [of.level] : [],
  sex: of.sex ? [of.sex] : [],
  age: text(of.age),
  height: text(of.heightCm),
  weight: writeThousands(of.weightG),
  muscles: of.muscles,
  activities: of.activities,
  equipment: of.equipment ? [of.equipment] : [],
  minutes: text(of.minutes ?? 45),
  weekdays: of.weekdays,
  time: of.workoutTime ?? '18:00',
  reminder: [of.reminderMinutes === null ? 'NONE' : String(of.reminderMinutes)],
});

/** Only the values of this step. Another screen can have changed the others. */
export function changes(step: PersonalStep, form: PersonalForm): Partial<PersonalProfile> {
  switch (step) {
    case 'GOALS':
      return { goals: [...form.goals] };
    case 'LEVEL':
      return { level: form.level[0] ?? null };
    case 'BODY':
      return {
        sex: form.sex[0] ?? null,
        age: readNumber(form.age, 'age'),
        heightCm: readNumber(form.height, 'heightCm'),
        weightG: readThousands(form.weight, 'bodyWeightG'),
      };
    case 'MUSCLES':
      return { muscles: [...form.muscles] };
    case 'ACTIVITIES':
      return { activities: [...form.activities] };
    case 'EQUIPMENT':
      return { equipment: form.equipment[0] ?? null, minutes: readNumber(form.minutes, 'minutes') };
    case 'SCHEDULE':
      return { weekdays: [...form.weekdays].sort() };
    case 'REMINDER':
      return {
        workoutTime: form.time || null,
        reminderMinutes: form.reminder[0] === 'NONE' ? null : Number(form.reminder[0]),
      };
    default:
      return {};
  }
}

export const NOTHING: PersonalProfile = {
  sex: null,
  age: null,
  heightCm: null,
  weightG: null,
  level: null,
  goals: [],
  muscles: [],
  activities: [],
  equipment: null,
  minutes: null,
  weekdays: [],
  workoutTime: null,
  reminderMinutes: 30,
};
