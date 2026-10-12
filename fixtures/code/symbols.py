# Symbols of a Python file: a module function and a class holding two
# methods.
#
# Definitions:
#   function greet
#   class Counter
#   function __init__
#   function bump
def greet(name):
    return "hello " + name


class Counter:
    def __init__(self):
        self.count = 0

    def bump(self, by=1):
        self.count += by
        return greet(str(self.count))
