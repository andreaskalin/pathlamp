// A generic class and three references to interfaces it does not
// define: one class, and no type reference counted as a definition.
//
// Definitions:
//   class Store
//   method put
//   method size
//
// References:
//   type Clock
//   type Key
//   type Item
import { Clock, Item, Key } from "./types";

export class Store<T> {
    private clock: Clock;

    put(key: Key, item: Item): void {
        this.clock.tick();
    }

    size(): number {
        return 0;
    }
}
