// Symbols of a JavaScript file.
//
// Definitions:
//   class Queue
//   function constructor
//   function push
//   function drain
//   function report
class Queue {
    constructor() {
        this.items = [];
    }

    push(item) {
        this.items.push(item);
    }
}

function drain(queue) {
    return queue.items.splice(0);
}

const report = (queue) => {
    return drain(queue).length;
};
