type Next = { label: string; run: () => void };
type Content = { text: string; next?: Next };

class Notice {
  content = $state.raw<Content>();

  show(text: string, next?: Next) {
    this.content = next ? { text, next } : { text };
  }

  clear = () => (this.content = undefined);
}

/** One short message about the last action. It stays until it is closed or replaced, so nobody has to hurry. */
export const notice = new Notice();
