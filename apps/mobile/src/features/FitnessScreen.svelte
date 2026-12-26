<script lang="ts">
  import type { FitnessRoute } from '../lib/router.svelte';
  import Activities from './activity/Activities.svelte';
  import ActivityEdit from './activity/ActivityEdit.svelte';
  import ActivityView from './activity/ActivityView.svelte';
  import Session from './activity/Session.svelte';
  import TimerStart from './activity/TimerStart.svelte';
  import CoachNew from './coach/CoachNew.svelte';
  import CompanionScreen from './companion/CompanionScreen.svelte';
  import DataScreen from './data/DataScreen.svelte';
  import ExportScreen from './data/ExportScreen.svelte';
  import ImportScreen from './data/ImportScreen.svelte';
  import ProblemsScreen from './data/ProblemsScreen.svelte';
  import Exercises from './gym/Exercises.svelte';
  import ExerciseView from './gym/ExerciseView.svelte';
  import QuickLog from './gym/QuickLog.svelte';
  import Ready from './gym/Ready.svelte';
  import RoutineEdit from './gym/RoutineEdit.svelte';
  import Routines from './gym/Routines.svelte';
  import HealthScreen from './health/HealthScreen.svelte';
  import Personalize from './personal/Personalize.svelte';
  import PersonalScreen from './personal/PersonalScreen.svelte';
  import Programs from './personal/Programs.svelte';
  import ProgramView from './personal/ProgramView.svelte';
  import Plan from './plan/Plan.svelte';
  import PlanEdit from './plan/PlanEdit.svelte';
  import PlanMove from './plan/PlanMove.svelte';
  import Reminders from './plan/Reminders.svelte';
  import Goals from './progress/Goals.svelte';
  import Progress from './progress/Progress.svelte';
  import BatteryHelp from './run/BatteryHelp.svelte';
  import Runs from './run/Runs.svelte';
  import RunScreen from './run/RunScreen.svelte';
  import Recap from './training/Recap.svelte';
  import Training from './training/Training.svelte';

  let { route }: { route: FitnessRoute } = $props();
</script>

{#if route.name === 'session'}<Session />
{:else if route.name === 'activities'}<Activities />
{:else if route.name === 'activity-view'}<ActivityView id={route.id} finished={route.finished} />
{:else if route.name === 'activity-edit'}<ActivityEdit id={route.id} planned={route.planned} />
{:else if route.name === 'quick-log'}<QuickLog id={route.id} planned={route.planned} />
{:else if route.name === 'timer-start'}<TimerStart />
{:else if route.name === 'routines'}<Routines />
{:else if route.name === 'routine-edit'}<RoutineEdit id={route.id} />
{:else if route.name === 'exercises'}<Exercises pick={route.pick} first={route.first} />
{:else if route.name === 'gym-ready'}<Ready occurrence={route.occurrence} />
{:else if route.name === 'exercise'}<ExerciseView id={route.id} />
{:else if route.name === 'plan'}<Plan />
{:else if route.name === 'plan-edit'}<PlanEdit id={route.id} start={route} rest={route.rest} />
{:else if route.name === 'plan-move'}<PlanMove workout={route.workout} />
{:else if route.name === 'reminders'}<Reminders />
{:else if route.name === 'progress'}<Progress />
{:else if route.name === 'goals'}<Goals />
{:else if route.name === 'recap'}<Recap />
{:else if route.name === 'training'}<Training />
{:else if route.name === 'coach-new'}<CoachNew />
{:else if route.name === 'personal'}<PersonalScreen />
{:else if route.name === 'personalize'}<Personalize
    step={route.step}
    queue={route.queue}
    total={route.total}
  />
{:else if route.name === 'companion'}<CompanionScreen />
{:else if route.name === 'programs'}<Programs />
{:else if route.name === 'program'}<ProgramView key={route.key} />
{:else if route.name === 'run'}<RunScreen occurrence={route.occurrence} />
{:else if route.name === 'runs'}<Runs />
{:else if route.name === 'run-battery'}<BatteryHelp />
{:else if route.name === 'data'}<DataScreen />
{:else if route.name === 'data-export'}<ExportScreen />
{:else if route.name === 'data-import'}<ImportScreen />
{:else if route.name === 'problems'}<ProblemsScreen />
{:else}<HealthScreen />
{/if}
