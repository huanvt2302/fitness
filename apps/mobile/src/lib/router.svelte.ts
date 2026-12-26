import { tick } from 'svelte';

import type {
  Exercise,
  GroupRef,
  MuscleGroup,
  OccurrenceRef,
  PeopleFilter,
  PersonalStep,
  PlannedWorkout,
  ProgramKey,
  ReportTarget,
} from './ipc';

export type TabName = 'activity' | 'coach' | 'feed' | 'profile';
/** One type for each name, so that a check of the name tells which other values there are. */
type Named<Name, Values = unknown> = Name extends string ? { name: Name } & Values : never;

export type Route =
  | Named<
      | TabName
      | 'friends'
      | 'search'
      | 'invite'
      | 'edit-profile'
      | 'settings'
      | 'privacy'
      | 'account'
      | 'appearance'
      | 'terms'
    >
  | Named<'post' | 'edit-post' | 'person', { id: string }>
  | { name: 'people'; filter: Exclude<PeopleFilter, 'FRIENDS' | 'RECEIVED'> }
  | { name: 'report'; kind: ReportTarget; id: string }
  | { name: 'delete'; what: 'content' | 'account' }
  | { name: 'compose'; group?: GroupRef }
  | GroupRoute
  | FitnessRoute;

/** `id: null` means new. */
export type GroupRoute =
  | Named<'groups' | 'notifications' | 'journey' | 'widget'>
  | Named<'group' | 'group-people', { id: string }>
  | { name: 'group-edit'; id: string | null }
  | Named<'challenge' | 'event', { groupId: string; id: string }>
  | { name: 'challenge-new'; groupId: string }
  | { name: 'event-edit'; groupId: string; id: string | null };

/** What a plan starts with. `remind`: an hour before. */
export type PlanStart = { date?: string; time?: string; title?: string; remind?: boolean };

/** `id: null` means new. */
export type FitnessRoute =
  | {
      name:
        | 'session'
        | 'activities'
        | 'timer-start'
        | 'routines'
        | 'plan'
        | 'reminders'
        | 'progress'
        | 'goals'
        | 'recap'
        | 'training'
        | 'coach-new'
        | 'personal'
        | 'programs'
        | 'companion';
    }
  | { name: 'run'; occurrence?: OccurrenceRef }
  | { name: 'runs' | 'run-battery' | 'health' | 'data' | 'data-export' | 'data-import' | 'problems' }
  /** `finished`: opened by the end of this workout. */
  | { name: 'activity-view'; id: string; finished?: boolean }
  | { name: 'exercise'; id: string }
  /**
   * One step of the personal values. With `queue` only these steps follow, `total` in all. Without it, all do.
   */
  | { name: 'personalize'; step: PersonalStep; queue?: PersonalStep[]; total?: number }
  | { name: 'program'; key: ProgramKey }
  | { name: 'activity-edit'; id: string | null; planned?: PlannedWorkout }
  | { name: 'quick-log'; id: string | null; planned?: PlannedWorkout }
  | { name: 'routine-edit'; id: string | null }
  /** `first`: the muscles whose exercises stand on top. */
  | { name: 'exercises'; pick?: (exercise: Exercise) => void; first?: MuscleGroup }
  /** A gym workout before it starts. `occurrence`: the planned one. */
  | { name: 'gym-ready'; occurrence?: OccurrenceRef }
  | ({ name: 'plan-edit'; id: string | null; rest?: boolean } & PlanStart)
  | { name: 'plan-move'; workout: PlannedWorkout };

export type Choice = {
  value: string;
  label: string;
  danger?: boolean;
  hint?: string;
  /** For a choice between values: whether it is the one of now. */
  chosen?: boolean;
};
export type Question = { title: string; text: string[]; choices: Choice[] };

class Dialog {
  answer: string | undefined;
  constructor(
    readonly question: Question,
    readonly close: (answer: string | undefined) => void,
  ) {}
}

type Entry = { id: number; route: Route; dialog?: Dialog; scroll: number; focus: Element | null };

let lastId = 0;
const entry = (route: Route, dialog?: Dialog): Entry => ({
  id: ++lastId,
  route,
  scroll: 0,
  focus: null,
  ...(dialog ? { dialog } : {}),
});

/** The browser history holds one step for each open screen or dialog, so Android's back gesture closes the last one. */
class Router {
  stack = $state.raw<Entry[]>([entry({ name: 'activity' })]);
  #going: { done: Promise<void>; finish: () => void } | undefined;

  current = $derived(this.stack.at(-1) as Entry);
  /** The screen under any dialog. */
  screen = $derived(this.stack.filter((item) => !item.dialog).at(-1) as Entry);

  start() {
    history.replaceState({ depth: 0 }, '');
    addEventListener('popstate', this.#popped);
  }

  stop() {
    removeEventListener('popstate', this.#popped);
    this.stack = [entry({ name: 'activity' })];
    this.#going?.finish();
    this.#going = undefined;
  }

  async push(route: Route) {
    await this.#open(entry(route));
  }

  /**
   * Closes a screen after its work, or opens `next` in its place. An answer can arrive after the person has
   * left the screen. Then nothing moves.
   */
  async close(screen: Entry, next?: Route) {
    await this.#going?.done;
    if (screen !== this.current) return;
    if (next) this.#replace(next);
    else await this.back();
  }

  back = (steps = 1): Promise<void> => {
    if (this.#going) return this.#going.done;
    const count = Math.min(steps, this.stack.length - 1);
    if (count < 1) return Promise.resolve();
    let finish = () => {};
    const done = new Promise<void>((resolve) => (finish = resolve));
    this.#going = { done, finish };
    history.go(-count);
    return done;
  };

  /** A step back that is still on its way ends first, because it can stop above the first screen. */
  home = async () => {
    await this.#going?.done;
    await this.back(this.stack.length - 1);
  };

  /** Training is always the first step, so back leads there from every other tab. */
  async tab(name: TabName) {
    await this.#going?.done;
    if (name === 'activity') return this.home();
    // A tab can also be opened from a screen above another one.
    if (this.stack.length > 2) await this.back(this.stack.length - 2);
    if (this.stack.length === 1) await this.push({ name });
    else this.#replace({ name });
  }

  /** Answers with the chosen value, or nothing when the dialog was closed. */
  ask(question: Question): Promise<string | undefined> {
    return new Promise((close) => {
      void this.#open(entry(this.current.route, new Dialog(question, close)));
    });
  }

  async confirm(title: string, text: string[], label: string): Promise<boolean> {
    const choices = [{ value: 'yes', label, danger: true }];
    return (await this.ask({ title, text, choices })) === 'yes';
  }

  answer(value?: string) {
    if (this.current.dialog) this.current.dialog.answer = value;
    void this.back();
  }

  /** Moves the focus to the screen's heading when the focused element has gone. */
  async refocus() {
    await tick();
    if (document.activeElement && document.activeElement !== document.body) return;
    document.querySelector<HTMLElement>('[data-current] h1')?.focus({ preventScroll: true });
  }

  #replace(route: Route) {
    this.stack = [...this.stack.slice(0, -1), entry(route)];
  }

  async #open(next: Entry) {
    await this.#going?.done;
    this.current.scroll = window.scrollY;
    this.current.focus = document.activeElement;
    history.pushState({ depth: this.stack.length }, '', `#/${this.stack.length}`);
    this.stack = [...this.stack, next];
  }

  #popped = (event: PopStateEvent) => {
    const depth = (event.state as { depth?: number } | null)?.depth ?? 0;
    const closed = this.stack.slice(depth + 1);
    if (closed.length) this.stack = this.stack.slice(0, depth + 1);
    this.#going?.finish();
    this.#going = undefined;
    for (const { dialog } of closed) dialog?.close(dialog.answer);
    if (closed.length) void this.#restore(this.current);
  };

  async #restore({ focus, scroll }: Entry) {
    await tick();
    if (focus instanceof HTMLElement && focus.isConnected) focus.focus({ preventScroll: true });
    await this.refocus();
    window.scrollTo(0, scroll);
  }
}

export const router = new Router();
