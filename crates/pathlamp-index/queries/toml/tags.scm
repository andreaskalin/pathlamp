; Tags of a TOML file, for tree-sitter-toml-ng: tables and arrays of
; tables as sections, the keys of their pairs as variables. Written for
; pathlamp (MIT).

(table
  [(bare_key) (dotted_key) (quoted_key)] @name) @definition.section

(table_array_element
  [(bare_key) (dotted_key) (quoted_key)] @name) @definition.section

(pair
  [(bare_key) (dotted_key) (quoted_key)] @name) @definition.variable
