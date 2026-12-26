<script lang="ts" module>
  /** Line drawings on a 24 by 24 grid, made for this app. */
  const shapes = {
    feed: 'M5 4h14v11H5zM5 19h14M8 12l3-3 2 2 2-2 2 2',
    friends:
      'M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3 19c0-3 2.5-5 6-5s6 2 6 5M16 5.5a3 3 0 0 1 0 5M18 14.5c2 .7 3 2.3 3 4.5',
    activity: 'M3 12h4l3-7 4 14 3-7h4',
    profile: 'M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21c0-4 3.5-6.5 8-6.5s8 2.5 8 6.5',
    back: 'M15 5l-7 7 7 7',
    next: 'M9 5l7 7-7 7',
    more: 'M12 5.5v.01M12 12v.01M12 18.5v.01',
    close: 'M6 6l12 12M18 6L6 18',
    refresh: 'M20 12a8 8 0 1 1-2.5-5.8M20 3v5h-5',
    lock: 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3',
    star: 'M12 4l2.4 5 5.6.7-4.1 3.8 1.1 5.5-5-2.8L7 19l1.1-5.5L4 9.7 9.6 9z',
    photo: 'M4 6h16v13H4zM4 16l5-5 4 4 2-2 5 4M15.5 10v.01',
    camera: 'M4 8h4l1.5-2.5h5L16 8h4v11H4zM12 16.5a3 3 0 1 0 0-6 3 3 0 0 0 0 6z',
    search: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM16 16l5 5',
    comment:
      'M12 4.5c4.8 0 8.5 3.1 8.5 7s-3.7 7-8.5 7c-1 0-2-.1-2.9-.4L4.5 20l1.1-3.6a6.4 6.4 0 0 1-2.1-4.9c0-3.9 3.7-7 8.5-7z',
    send: 'M12 19V5.5M6 11l6-6 6 6',
    settings: 'M4 7h9M17 7h3M15 9.5v-5M4 17h3M11 17h9M9 19.5v-5',
    alert: 'M12 4L2.5 20h19zM12 10v4.5M12 17.3v.01',
    done: 'M5 12.5l4.5 4.5L19 7.5',
    wait: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3.5 2',
    calendar: 'M4 6h16v14H4zM4 10.5h16M8.5 3.5v4M15.5 3.5v4',
    chart: 'M4 20h16M7 20v-6M12 20V6M17 20v-9',
    bell: 'M6 17V11a6 6 0 0 1 12 0v6l1.5 1.5h-15zM10 21h4',
    list: 'M9 6h11M9 12h11M9 18h11M4.5 6v.01M4.5 12v.01M4.5 18v.01',
    pause: 'M9 5.5v13M15 5.5v13',
    play: 'M8 5l11 7-11 7z',
    undo: 'M8.5 13L4 8.5 8.5 4M4 8.5h10a5.5 5.5 0 0 1 0 11H9',
    handle: 'M5 8h14M5 12h14M5 16h14',
    target: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z',
    code: 'M4 7h16v10H4zM8 12h.01M12 12h.01M16 12h.01',
    path: 'M6 20.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM18 8.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM8.5 18H15a3 3 0 0 0 0-6H9a3 3 0 0 1 0-6h6.5',
    bike: 'M6 19a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM18 19a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM6 15.5L9.5 8.5H15l3 7M9.5 8.5l3 7h-6M15 8.5L14 5.5h2.5M8 8.5h3',
    waves: 'M3 8.5c2-2 4-2 6 0s4 2 6 0 4-2 6 0M3 15.5c2-2 4-2 6 0s4 2 6 0 4-2 6 0',
    CHEER: 'M4 20l4.5-11 6.5 6.5zM14 4v2.5M20 10h-2.5M18.5 5.5l-2.5 2.5',
    STRONG: 'M7 7v10M17 7v10M4 9.5v5M20 9.5v5M7 12h10',
    FIRE: 'M12 3c.5 3.5 5.5 5.5 5.5 11a5.5 5.5 0 0 1-11 0c0-2.5 1.5-3.5 2-5.5 1 .5 1.8 1.5 2 2.5 1.5-2 2-5 1.5-8z',
    coach:
      'M11 4l1.7 4.8 4.8 1.7-4.8 1.7L11 17l-1.7-4.8-4.8-1.7 4.8-1.7zM18.5 14.5l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z',
    HEART: 'M12 20s-7.5-4.7-7.5-10A4.3 4.3 0 0 1 12 7.5 4.3 4.3 0 0 1 19.5 10c0 5.3-7.5 10-7.5 10z',
  };
  export type IconName = keyof typeof shapes;
</script>

<script lang="ts">
  let { name, size = 24, filled = false }: { name: IconName; size?: number; filled?: boolean } = $props();
</script>

<svg
  class="shrink-0"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? 'currentColor' : 'none'}
  stroke="currentColor"
  stroke-width={name === 'more' ? 3 : 1.8}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={shapes[name]} />
</svg>
