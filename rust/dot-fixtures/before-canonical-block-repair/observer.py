"""Retained initial DOT observation algorithm before whole-block comparison strengthening."""

import re

def _canonical(text, identities):
    """Rename only DOT identifiers, preserving labels, cluster contents and edge identity."""
    def name(value):
        number = int(value)
        if number in identities:
            return identities[number]
        if number < 100000:
            return "v" + str(number)
        raise ValueError("DOT output contains an unobserved AST identity")
    lines = text.splitlines(keepends=True)
    records = []
    index = 0
    while index < len(lines):
        line = lines[index]
        match = re.match(r"subgraph cluster_(\d+) \{\n$", line)
        if match:
            block = ["subgraph cluster_" + name(match[1]) + " {\n"]
            index += 1
            while lines[index] != "}\n":
                item = lines[index]
                member = re.match(r"  (\d+);\n$", item)
                block.append("  " + name(member[1]) + ";\n" if member else item)
                index += 1
            records.append("".join(block) + "}\n")
        else:
            edge = re.match(r"(\d+) -> (\d+)(.*)\n$", line)
            node = re.match(r"(\d+)( \[.*)\n$", line)
            legend = re.match(r"legend -> (\d+)(.*)\n$", line)
            if edge:
                line = name(edge[1]) + " -> " + name(edge[2]) + edge[3] + "\n"
            elif node:
                line = name(node[1]) + node[2] + "\n"
            elif legend:
                line = "legend -> " + name(legend[1]) + legend[2] + "\n"
            records.append(line)
        index += 1
    return sorted(records)
