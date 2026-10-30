# Two classes with methods, and a function: with tree-sitter the
# methods nest in their class, one level down.
#
# Definitions:
#   class Reader 1
#   method __init__ 2
#   method read 2
#   class Writer 1
#   method __init__ 2
#   method write 2
#   method close 2
#   function main 1
class Reader:
    def __init__(self, path):
        self.path = path

    def read(self):
        return open(self.path).read()


class Writer:
    def __init__(self, path):
        self.path = path

    def write(self, text):
        with open(self.path, "w") as out:
            out.write(text)

    def close(self):
        pass


def main():
    Writer("out.txt").write(Reader("in.txt").read())
