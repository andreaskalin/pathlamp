; Tags of a shell script, for tree-sitter-bash: function definitions in
; both forms (`name() { … }` and `function name { … }`) and the commands
; that call a name. Written for codeless (MIT).

(function_definition
  name: (word) @name) @definition.function

(command
  name: (command_name
    (word) @name)) @reference.call
