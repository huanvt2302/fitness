<script lang="ts">
  import { tick } from 'svelte';

  import { t } from '../i18n';
  import { router } from '../router.svelte';
  import Icon from './Icon.svelte';

  type Props = {
    name: string;
    index: number;
    count: number;
    move: (from: number, to: number) => void;
  };
  /** Stands in an `li`. Dragging it changes the order of the list; a tap or the arrow keys do too. */
  let { name, index, count, move }: Props = $props();

  /** How near to the edge of the window the list begins to scroll, below and above the fixed bars. */
  const EDGE = 130;
  /** A finger that moves less than this has tapped. */
  const TAP = 5;

  type Drag = {
    items: HTMLElement[];
    /** Middle of each item on the page. */
    middles: number[];
    least: number;
    most: number;
    height: number;
    startY: number;
    clientY: number;
    to: number;
    moved: boolean;
  };
  let handle: HTMLButtonElement;
  let drag: Drag | undefined;
  let dragged = false;

  function begin(event: PointerEvent) {
    const item = handle.closest('li');
    if (!item?.parentElement || !event.isPrimary || event.button !== 0) return;
    handle.setPointerCapture(event.pointerId);
    const items = [...item.parentElement.children] as HTMLElement[];
    const boxes = items.map((other) => other.getBoundingClientRect());
    const own = item.getBoundingClientRect();
    const [first, second] = boxes;
    const gap = first && second ? second.top - first.bottom : 0;
    drag = {
      items,
      middles: boxes.map((box) => box.top + box.height / 2 + scrollY),
      least: (first?.top ?? own.top) - own.top,
      most: (boxes.at(-1)?.bottom ?? own.bottom) - own.bottom,
      height: own.height + gap,
      startY: event.clientY + scrollY,
      clientY: event.clientY,
      to: index,
      moved: false,
    };
    dragged = false;
  }

  function follow(event: PointerEvent) {
    if (!drag) return;
    drag.clientY = event.clientY;
    if (!drag.moved) {
      if (Math.abs(event.clientY + scrollY - drag.startY) < TAP) return;
      drag.moved = dragged = true;
      drag.items[index]?.setAttribute('data-dragged', '');
      requestAnimationFrame(scroll);
    }
    place(drag);
  }

  function place(now: Drag) {
    const offset = Math.min(now.most, Math.max(now.least, now.clientY + scrollY - now.startY));
    const half = (now.height * Math.sign(offset)) / 2;
    const edge = (now.middles[index] ?? 0) + offset + half;
    const passed = (middle: number, i: number) => (i > index ? edge > middle : i < index && edge < middle);
    now.to = index + Math.sign(offset) * now.middles.filter(passed).length;
    now.items.forEach((item, i) => {
      const isBetween = i > index ? i <= now.to : i < index && i >= now.to;
      const shift = i === index ? offset : isBetween ? now.height * Math.sign(index - i) : 0;
      item.style.transform = shift ? `translateY(${shift}px)` : '';
    });
  }

  function scroll() {
    if (!drag) return;
    const below = drag.clientY - (innerHeight - EDGE);
    const above = drag.clientY - EDGE;
    const by = below > 0 ? below : above < 0 ? above : 0;
    if (by) {
      scrollBy(0, Math.max(-10, Math.min(10, by / 6)));
      place(drag);
    }
    requestAnimationFrame(scroll);
  }

  function end(isDone: boolean) {
    if (!drag) return;
    const { items, to } = drag;
    drag = undefined;
    for (const item of items) {
      item.style.transform = '';
      item.removeAttribute('data-dragged');
    }
    if (isDone && to !== index) move(index, to);
  }

  async function step(by: number) {
    const to = index + by;
    if (to < 0 || to >= count) return;
    move(index, to);
    // The browser drops the focus of an element that changes its place.
    await tick();
    handle.focus();
  }

  async function onclick() {
    if (dragged) return void (dragged = false);
    const choices = [
      ...(index > 0 ? [{ value: '-1', label: t('order.up') }] : []),
      ...(index < count - 1 ? [{ value: '1', label: t('order.down') }] : []),
    ];
    if (!choices.length) return;
    const answer = await router.ask({ title: name, text: [t('order.hint')], choices });
    if (answer !== undefined) await step(Number(answer));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    event.preventDefault();
    void step(event.key === 'ArrowUp' ? -1 : 1);
  }
</script>

<button
  bind:this={handle}
  type="button"
  class="grid size-12 shrink-0 cursor-grab touch-none place-items-center text-muted select-none"
  aria-label={t('order.handle', { name, position: index + 1, count })}
  onpointerdown={begin}
  onpointermove={follow}
  onpointerup={() => end(true)}
  onpointercancel={() => end(false)}
  oncontextmenu={(event) => event.preventDefault()}
  onclick={() => void onclick()}
  {onkeydown}
>
  <Icon name="handle" />
</button>
