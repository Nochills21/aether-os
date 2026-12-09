from pathlib import Path

p = Path("src/capture.rs")
text = p.read_text(encoding="utf-8")

depth = 0
in_block = False
in_line = False
in_str = False
escape = False
i = 0
opens = []
closes = []

while i < len(text):
    c = text[i]
    # block comment
    if not in_str and not in_line and not in_block and text[i:i+2] == "/*":
        in_block = True
        i += 1
        continue
    if in_block and text[i:i+2] == "*/":
        in_block = False
        i += 1
        continue
    if in_block:
        i += 1
        continue
    # line comment
    if not in_str and not in_block and text[i:i+2] == "//":
        in_line = True
        i += 1
        continue
    if in_line and c == "\n":
        in_line = False
        i += 1
        continue
    if in_line:
        i += 1
        continue
    # string
    if not in_str and c == '"':
        in_str = True
        i += 1
        continue
    if in_str:
        if escape:
            escape = False
        elif c == "\\":
            escape = True
        elif c == '"':
            in_str = False
        i += 1
        continue
    if c == "{":
        depth += 1
        opens.append(i)
    elif c == "}":
        depth -= 1
        closes.append(i)
        if depth < 0:
            print("NEGATIVE_DEPTH_AT_CHAR", i)
            print("CONTEXT", repr(text[max(0,i-160):i+160]))
            raise SystemExit(0)
    i += 1

print("FINAL_DEPTH", depth)
print("TOTAL_OPENS", len(opens))
print("TOTAL_CLOSERS", len(closes))
print("LAST_OPENER_CHAR", opens[-1] if opens else None)
print("LAST_CLOSE_CHAR", closes[-1] if closes else None)
print("UNCLOSED_OPENERS_LEFT", depth)
