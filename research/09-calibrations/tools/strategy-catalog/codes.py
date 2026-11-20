"""Which file stems are catch codes (emulator/docs/plans/ledger-format.md section 14.7).

import.py writes a member's `catch` by these rules, and gen.py refuses a ledger whose member
`catch` breaks them, so a hand edit is held to the same rule as the import.
"""
import re

# File names the catalogue says are not catch codes (strategy-catalog.md, 'What a label grades').
NOT_CATCH = {"BERTHA", "KID2"}
# A note on a listed code that says the code is only a file name.
FILE_NAME_NOTE = re.compile(r"file name only|a file name|not a catch code")


def listed_codes(cell):
    """The codes a catch_codes cell lists as codes: its comma- and semicolon-separated items, with
    the text in parentheses and brackets left out, up to the first ':' outside them ('JHM1: the VID
    text ...'). An item whose own note says it is a file name ('1DKD (file name only)', 'BERTHA (a
    file name, not a catch code)') is left out. Prose in a note ('T4M02.bin is a further T4M0-named
    file') is never an item."""
    items, text, notes, note, depth = [], "", [], "", 0
    for ch in cell + ",":
        if ch in "([":
            if depth:
                note += ch
            depth += 1
        elif ch in ")]" and depth:
            depth -= 1
            if depth:
                note += ch
            else:
                notes.append(note)
                note = ""
        elif depth:
            note += ch
        elif ch in ",;:":
            if text.strip() and not any(FILE_NAME_NOTE.search(n) for n in notes):
                items.append(text.strip())
            text, notes = "", []
            if ch == ":":
                break
        else:
            text += ch
    return items


def is_catch(code, cell):
    """True when `code` (a file stem) may be a member's catch code under the catch_codes cell:
    letters and digits, not a file name the catalogue names, and listed in the cell as a code, case
    for case (so 'la3' and 'aa', for codes LA3 and AA, are not)."""
    return bool(re.fullmatch(r"[A-Za-z0-9]+", code)) and code not in NOT_CATCH and code in listed_codes(cell)
