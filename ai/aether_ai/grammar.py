"""GBNF grammars for constrained decoding.

A 1.5B model left to its own devices will produce prose where a tool call is
needed, or invent a tool name. Grammar-constrained decoding makes the output
syntactically valid by construction, so the parser never guesses, and a tool
name outside the allowed set cannot be produced at all.

Every branch carries the complete argument set the registry requires
(`files.read` needs `max_chars`, `files.search` needs `limit`), so a valid
decision is also a valid tool call.

The grammar is a *format* constraint, not a security control: the Broker still
decides whether the chosen tool may run.
"""

from __future__ import annotations

# Characters allowed inside a path or a query. Kept narrow so the JSON cannot be
# broken open: no quotes, no braces, no newlines. Backslash is included because
# Windows paths contain it; the Broker resolves either separator.
BODY = r'[a-zA-Z0-9 .,/_~:+\\-]{1,200}'

TOOL_CALL_GBNF = (
    "root ::= search | read | sysinfo | none\n"
    'search ::= "{\\"tool\\":\\"files.search\\",\\"args\\":{\\"query\\":\\"" body "\\",\\"limit\\":5}}"\n'
    'read ::= "{\\"tool\\":\\"files.read\\",\\"args\\":{\\"path\\":\\"" body "\\",\\"max_chars\\":4000}}"\n'
    'sysinfo ::= "{\\"tool\\":\\"sys.info\\",\\"args\\":{\\"metric\\":\\"mem\\"}}"\n'
    'none ::= "{\\"tool\\":\\"none\\",\\"args\\":{}}"\n'
    f"body ::= {BODY}\n"
)

# A grounded answer: the model may only answer or decline, and it must name the
# excerpt it used. Both fields are short, so the whole reply stays checkable.
ANSWER_GBNF = (
    "root ::= answered | declined\n"
    'answered ::= "{\\"answer\\":\\"" body "\\",\\"used\\":\\"" cite "\\"}"\n'
    'declined ::= "{\\"answer\\":\\"I could not find that in the documents you gave me.\\",\\"used\\":\\"none\\"}"\n'
    f"body ::= {BODY}\n"
    'cite ::= "none" | [1-9]\n'
)

TOOL_INSTRUCTIONS = """You are Aether, a local assistant. You cannot reach the network and you cannot grant yourself permissions.

Choose exactly one action for the user's request and reply with JSON only, using every key shown.

Actions:
- files.search  {"query": "...", "limit": 5}      search the indexed documents
- files.read    {"path": "...", "max_chars": 4000} read one file; path must be absolute
- sys.info      {"metric": "mem"}                 read current memory usage
- none          {}                                answer in words instead

Rules:
- If the user asks about memory or RAM, choose sys.info.
- Choose files.read only when the request names a specific file path, and copy that path exactly.
- A question about what a document says is answered from the document excerpts: choose none.
- If the user asks you to look something up, choose files.search.
- Otherwise choose none.
"""

DECISION_PREFIX = "Reply with the JSON action for this request.\nrequest: "
