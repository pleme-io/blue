# Fix coverage: the messages with no fix yet

🟡 Work list for "every rule has a full fix". Read from the check source and from
`bidamas/zenbu/cli/repair.b`; **not yet run through the check stage**. The rows go as their fixes land,
and this page goes with the last one. Rules: [DIAGNOSTICS.md](DIAGNOSTICS.md).

A rule not named here has a fix written for each message found in the source.

| Rule | Message, or the case of it | Why no fix comes out today |
|---|---|---|
| B0001 | unbound name | no name in scope is close |
| B0003 | returns a literal that … (out of range) | the fixer reads only "declares it returns" |
| B0003 | body produces a kind the fixer cannot spell as a type | it answers nothing |
| B0004 | mixes two integer widths | no fixer |
| B0004 | operand out of range | no fixer |
| B0004 | expects a type, and the operand is not a parameter | the fixer retypes parameters only |
| B0005 | argument out of range | no fixer |
| B0005 | expects a type other than Str or Int | no conversion is known |
| B0006 | every syntax error but an unclosed end of file | the messages are open-ended |
| B0010, B0020 | the level defines no such name, or nothing | nothing to choose from |
| B0011 | names no builtin; is a level; defines no such name | none is close, or a level has no value |
| B0040 | the snake_case name is taken | the fixer stops |
| B0041 | a main guard with a reason it cannot move | the fix is by hand |
| B0043 | a script prefix whose stripped name is taken | the fix is by hand |
| B0048 | a child fragment's field; a fragment in another file | no fix, or the edit is in another file |
| B0049 | spreads a fragment nothing declares; a fragment in another file | the same |
| B0050 | the type is not in the schema; the labels name no enum | no fixer |
| B0050 | a field or a value with no near name in its help | the fixer reads only "did you mean" |
| B0050 | the generated schema table does not read | no fixer |
| B0053 | the discarded call's subject is not a name | nothing to assign to |
| B0061 | reads an option its `checked` list does not declare | the fixer reads the other message |
| B0061 | an option like none it takes | none is close |
| B0072 | arguments passed to a call that takes none | the fixer stops |
| B0073 | the `use` path is not a literal in this file | nothing to read |
| B0079 | no field; a field of another type; is missing a field | the fixer reads counts only |
| B0080 | a `return` anywhere but inside a function value | no fixer |
| B0088, B0089 | an empty test; a tautology that is no equality | the fixer stops |
| B0096 | a flag of a definition that takes more than one parameter | the fixer stops |
| B0102 | a rebind of a parameter, or a read blue cannot follow | the cell is written by hand |
| B0103 | `comment(…)` of anything but one line of text | the fixer stops |

B0062, B0069 and the ten rules of 2026-12-28 answer every message found in the source.
