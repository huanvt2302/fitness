type Content = { text: string; undo?: () => void };

class Notice {
  content = $state.raw<Content>();

  show(text: string, undo?: () => void) {
    this.content = undo ? { text, undo } : { text };
  }

  clear = () => (this.content = undefined);
}

/** One short message about the last action. It stays until it is closed or replaced, so nobody has to hurry. */
export const notice = new Notice();
