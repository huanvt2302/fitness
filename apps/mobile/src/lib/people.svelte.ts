/** Tells open lists to ask the server again after a relationship changed. */
class People {
  version = $state(0);
  changed = () => void this.version++;
  reset() {
    this.version = 0;
  }
}

export const people = new People();
