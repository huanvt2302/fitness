import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import { isUnclear } from './errors';
import { call, commandError, type GroupDetail, type GroupsView, type GroupView, type IpcError } from './ipc';
import { posts } from './posts.svelte';

/** Another part of the group is missing, not the group. */
const isGone = (error: IpcError) => error.code === 'NOT_FOUND' && !error.fields.length;

/** What every open screen knows about groups, so that a change on one screen shows on the others. */
class Groups {
  /** The groups and invitations of the person, as last read. */
  view = $state.raw<GroupsView>();
  #details = new SvelteMap<string, GroupView>();
  #gone = new SvelteSet<string>();
  #clock = 0;
  /** When the question was asked whose answer is known of a group. */
  #known = new Map<string, number>();
  #listKnown = 0;

  get = (id: string): GroupView | undefined => this.#details.get(id);
  isGone = (id: string) => this.#gone.has(id);

  async loadList() {
    const asked = ++this.#clock;
    const view = await call('group_list');
    if (asked < this.#listKnown) return;
    this.#listKnown = asked;
    this.view = view;
  }

  async load(id: string) {
    const asked = ++this.#clock;
    try {
      this.#keep(await call('group_get', { groupId: id }), asked);
    } catch (error) {
      if (isGone(commandError(error))) this.remove(id);
      throw error;
    }
  }

  /** Shows the answer to a change at once. After a lost one, or when a part is missing, the group is read again. */
  async change(id: string, command: Promise<GroupDetail>): Promise<GroupDetail> {
    const asked = ++this.#clock;
    try {
      const group = await command;
      this.#keep({ group, savedAtMs: null }, asked);
      return group;
    } catch (error) {
      const detail = commandError(error);
      if (isGone(detail)) this.remove(id);
      else if (isUnclear(detail) || detail.code === 'NOT_FOUND') await this.load(id).catch(() => undefined);
      throw error;
    }
  }

  async create(name: string): Promise<GroupDetail> {
    const asked = ++this.#clock;
    const group = await call('group_create', { name });
    this.#keep({ group, savedAtMs: null }, asked);
    void this.loadList().catch(() => undefined);
    return group;
  }

  /** The person's own posts for this group are visible only to them now, and the ones of others are gone. */
  remove(id: string) {
    this.#known.set(id, ++this.#clock);
    this.#details.delete(id);
    if (this.#gone.has(id)) return;
    this.#gone.add(id);
    posts.changed();
    void this.loadList().catch(() => undefined);
  }

  reset() {
    this.#listKnown = ++this.#clock;
    this.view = undefined;
    this.#details.clear();
    this.#gone.clear();
    this.#known.clear();
  }

  /** An answer can arrive late. It never replaces what was asked or changed after its question. */
  #keep(view: GroupView, asked: number) {
    const { id } = view.group;
    if (asked < (this.#known.get(id) ?? 0)) return;
    this.#known.set(id, asked);
    this.#details.set(id, view);
    this.#gone.delete(id);
    if (view.savedAtMs === null) this.#list(view.group);
  }

  /** The list shows the same without another question. */
  #list({ id, name, isOwner, members }: GroupDetail) {
    if (!this.view) return;
    const { lists } = this.view;
    const card = { id, name, isOwner, memberCount: members.length };
    const cards = lists.groups.map((group) => (group.id === id ? card : group));
    this.view = { ...this.view, lists: { ...lists, groups: cards } };
  }
}

export const groups = new Groups();
