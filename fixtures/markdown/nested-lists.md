# Nested Lists

Deeply nested lists mixing ordered, unordered and task items, with
paragraphs and code blocks inside items.

- Level 1
  - Level 2
    - Level 3
      - Level 4
        - Level 5
          - Level 6
            - Level 7, the deepest
- Level 1 again, with a paragraph

  A second paragraph inside the item.

  ```rust
  fn inside_a_list_item() -> u32 {
      42
  }
  ```

  - Nested after the code block
    - And deeper

1. Ordered top level
   - Unordered inside ordered
     1. Ordered inside that
        - [ ] Open task
        - [x] Done task
          ```sh
          echo "code in a nested task item"
          ```
     2. Second ordered item
   - Back in the unordered list
2. Second ordered item

   Paragraph belonging to item two.

   1. Nested ordered
   2. Another nested

- [ ] Task at the top
  - [x] Done subtask
    1. Ordered under a task
       - [ ] Task under an ordered item
* Star marker list
  + Plus marker list
    - Dash marker list
