"""e15s00 spike: measure how much of real Excel workbooks converts to 8ball, and prototype the translator.

Throwaway. Run from the repo root:

    uv run --with openpyxl --with pyyaml python specs/epics/e15-excel-model-import/spike/measure.py \
        measure /tmp/e15-xlsx/*.xlsx > specs/epics/e15-excel-model-import/spike/measurements.json
    uv run --with openpyxl --with pyyaml python specs/epics/e15-excel-model-import/spike/measure.py \
        fixtures > specs/epics/e15-excel-model-import/spike/roundtrip.jsonl
    uv run --with openpyxl --with pyyaml python specs/epics/e15-excel-model-import/spike/measure.py \
        check /tmp/e15-xlsx /tmp/e15-out > specs/epics/e15-excel-model-import/spike/check.json
    uv run --with openpyxl --with pyyaml python specs/epics/e15-excel-model-import/spike/measure.py \
        translate WORKBOOK.xlsx SHEET!CELL [SHEET!CELL ...] > model.8ball.yaml

openpyxl reads formulas as strings; the Excel tokenizer ships with openpyxl, the parser below is a small
Pratt parser over its tokens.
"""

import json
import os
import re
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

import openpyxl
import yaml
from openpyxl.formula.tokenizer import Token, Tokenizer
from openpyxl.utils import column_index_from_string, get_column_letter
from openpyxl.worksheet.formula import ArrayFormula, DataTableFormula

REPO = Path(__file__).resolve().parents[4]
SPIKE = Path(__file__).resolve().parent


def supported_funcs():
    """8ball's function list, parsed from crates/eightball-formula/src/func.rs (enum Func)."""
    src = (REPO / "crates/eightball-formula/src/func.rs").read_text()
    body = src.split("pub enum Func {", 1)[1].split("}", 1)[0]
    return {w.upper() for w in re.findall(r"^\s*([A-Z][a-z0-9]*),", body, re.M)}


SUPPORTED = supported_funcs()
# Aggregates whose range arguments the translator expands into a list of node names (blank and text cells
# skipped, as Excel skips them inside ranges). SUMPRODUCT and INDEX get their own rewrites.
EXPAND_ALL = {"SUM", "AVERAGE", "MIN", "MAX", "PRODUCT", "COUNT", "MEDIAN", "AND", "OR", "XOR", "IRR"}
EXPAND_AFTER_FIRST = {"NPV"}
VOLATILE = {"INDIRECT", "OFFSET"}
# Spike recommendation (scenario b): the missing functions the sample uses, ranked by cells unlocked in
# `greedy_function_ranking` (VLOOKUP 405 cells, NORMSDIST 16, HLOOKUP 7, STDEV 1).
RECOMMENDED = {"VLOOKUP", "HLOOKUP", "NORMSDIST", "STDEV"}
TEXT_FEATURES = {"text-compare", "text-literal", "concat", "text-input", "text-value"}


# ---------------------------------------------------------------- parsing


class ParseError(Exception):
    pass


def fname(tok):
    n = tok.value[:-1].upper()
    for p in ("_XLFN._XLWS.", "_XLFN.", "_XLWS."):
        n = n.removeprefix(p)
    return n


INFIX = {":": 8, " ": 7, ",": 6, "^": 5, "*": 4, "/": 4, "+": 3, "-": 3, "&": 2,
         "=": 1, "<>": 1, "<": 1, ">": 1, "<=": 1, ">=": 1}
NEG_BP = 5.5  # Excel: negation binds tighter than ^ (-2^2 = 4)
PCT_BP = 5.6


def parse(formula):
    toks = [t for t in Tokenizer(formula).items]
    # whitespace between two operands is the intersection operator; elsewhere it is ignored
    clean = []
    for i, t in enumerate(toks):
        if t.type == Token.WSPACE:
            prev = clean[-1] if clean else None
            nxt = toks[i + 1] if i + 1 < len(toks) else None
            if prev and nxt and (prev.type == Token.OPERAND or prev.subtype == Token.CLOSE) and (
                nxt.type == Token.OPERAND or nxt.type == Token.FUNC and nxt.subtype == Token.OPEN
                or nxt.type == Token.PAREN and nxt.subtype == Token.OPEN):
                clean.append(Token(" ", Token.OP_IN))
            continue
        clean.append(t)
    pos = 0

    def peek():
        return clean[pos] if pos < len(clean) else None

    def take():
        nonlocal pos
        pos += 1
        return clean[pos - 1]

    def expr(min_bp=0, in_args=False):
        t = take()
        if t.type == Token.OPERAND:
            if t.subtype == Token.NUMBER:
                lhs = ("num", t.value)
            elif t.subtype == Token.TEXT:
                lhs = ("str", t.value[1:-1].replace('""', '"'))
            elif t.subtype == Token.LOGICAL:
                lhs = ("bool", t.value.upper())
            elif t.subtype == Token.ERROR:
                lhs = ("err", t.value)
            else:
                lhs = ("ref", t.value)
        elif t.type == Token.OP_PRE:
            rhs = expr(NEG_BP, in_args)
            lhs = ("neg", rhs) if t.value == "-" else rhs
        elif t.type == Token.PAREN and t.subtype == Token.OPEN:
            lhs = ("paren", expr(0))
            if take().subtype != Token.CLOSE:
                raise ParseError("expected )")
        elif t.type == Token.FUNC and t.subtype == Token.OPEN:
            name, args = fname(t), []
            if peek().subtype == Token.CLOSE:
                take()
            else:
                while True:
                    if peek().type == Token.SEP or peek().subtype == Token.CLOSE:
                        args.append(("empty",))
                    else:
                        args.append(expr(0, in_args=True))
                    s = take()
                    if s.subtype == Token.CLOSE:
                        break
            lhs = ("call", name, args)
        elif t.type == Token.ARRAY:
            rows, row = [], []
            while True:
                s = take()
                if s.type == Token.ARRAY and s.subtype == Token.CLOSE:
                    rows.append(row)
                    break
                if s.type == Token.SEP:
                    if s.subtype == Token.ROW:
                        rows.append(row)
                        row = []
                    continue
                if s.type == Token.ARRAY:  # inner row brackets
                    continue
                row.append(s.value)
            lhs = ("array", rows)
        else:
            raise ParseError(f"unexpected token {t.value!r}")
        while True:
            t = peek()
            if t is None:
                break
            if t.type == Token.OP_POST:
                take()
                lhs = ("pct", lhs)
                continue
            if t.type == Token.SEP and not in_args and t.subtype == Token.ARG and min_bp < INFIX[","]:
                # union operator inside parentheses: (A1:A3,B1:B3)
                take()
                lhs = ("bin", ",", lhs, expr(INFIX[","] + 1))
                continue
            if t.type != Token.OP_IN:
                break
            bp = INFIX[t.value]
            if bp <= min_bp:
                break
            take()
            lhs = ("bin", t.value, lhs, expr(bp, in_args))  # all Excel binary operators are left-associative
        return lhs

    tree = expr(0)
    if pos != len(clean):
        raise ParseError(f"trailing tokens at {pos}")
    return tree


# ---------------------------------------------------------------- references

CELL_RE = re.compile(r"^\$?([A-Z]{1,3})\$?(\d+)$")
COL_RE = re.compile(r"^\$?([A-Z]{1,3}):\$?([A-Z]{1,3})$")
ROW_RE = re.compile(r"^\$?(\d+):\$?(\d+)$")


def split_ref(text):
    """'[1]Sheet 1'!$A$1:B2 -> (external, sheet or None, local part)."""
    ext = None
    m = re.match(r"^'?\[(\d+)\]", text)
    if m:
        ext = m.group(1)
    if "!" in text:
        sheet, local = text.rsplit("!", 1)
        sheet = sheet.strip("'").replace("''", "'")
        sheet = re.sub(r"^\[\d+\]", "", sheet)
        return ext, sheet, local
    return ext, None, text


def cell_range(local):
    """A1 or A1:B2 -> list of (col, row) or None."""
    parts = local.upper().split(":")
    ms = [CELL_RE.match(p) for p in parts]
    if not all(ms) or len(parts) > 2:
        return None
    (c1, r1), (c2, r2) = [(column_index_from_string(m.group(1)), int(m.group(2))) for m in (ms[0], ms[-1])]
    return [(c, r) for r in range(min(r1, r2), max(r1, r2) + 1) for c in range(min(c1, c2), max(c1, c2) + 1)]


class Book:
    def __init__(self, path):
        self.path = Path(path)
        self.wb = openpyxl.load_workbook(path)
        self.vals = openpyxl.load_workbook(path, data_only=True)
        self.sheets = {ws.title: ws for ws in self.wb.worksheets}
        self.names = {}  # lowercase defined name -> (sheet or None, local text, original name)
        for n, d in self.wb.defined_names.items():
            self.names[n.lower()] = (n, d.attr_text)
        for ws in self.wb.worksheets:
            for n, d in ws.defined_names.items():
                self.names.setdefault(n.lower(), (n, d.attr_text))

    def raw(self, sheet, c, r):
        ws = self.sheets.get(sheet)
        return None if ws is None else ws.cell(r, c).value

    def cached(self, sheet, c, r):
        ws = self.vals[sheet] if sheet in self.vals.sheetnames else None
        return None if ws is None else ws.cell(r, c).value


def is_formula(v):
    return isinstance(v, (ArrayFormula, DataTableFormula)) or isinstance(v, str) and v.startswith("=")


# ---------------------------------------------------------------- analysis


def resolve(book, sheet, text, kinds):
    """Reference text -> (sheet, [(col,row)]) or None; records reference kinds."""
    ext, rsheet, local = split_ref(text)
    if ext is not None:
        kinds.add("external-link")
        return None
    if "[" in local:
        kinds.add("table-ref")
        return None
    target = rsheet or sheet
    if rsheet and rsheet != sheet:
        kinds.add("cross-sheet")
    if rsheet and rsheet not in book.sheets:
        kinds.add("missing-sheet")
        return None
    cells = cell_range(local)
    if cells is not None:
        kinds.add("range" if len(cells) > 1 or ":" in local else "cell")
        return target, cells
    if COL_RE.match(local.upper()) or ROW_RE.match(local.upper()):
        kinds.add("whole-col-row")
        return None
    nm = book.names.get(local.lower())
    if nm:
        kinds.add("named-range")
        _, attr = nm
        sub = set()
        res = resolve(book, sheet, attr, sub) if "!" in attr else None
        if res is None:
            kinds.add("named-range-unresolved")
        elif res[0] != sheet:
            kinds.add("cross-sheet")
        return res
    kinds.add("unknown-name")
    return None


def analyse_expr(book, sheet, node, feats, deps, ctx="scalar"):
    """Walk an AST, collecting blockers/features (`feats`) and precedent cells (`deps`)."""
    k = node[0]
    if k == "ref":
        kinds = set()
        res = resolve(book, sheet, node[1], kinds)
        feats.update("ref:" + x for x in kinds)
        if res:
            s, cells = res
            deps.update((s, c, r) for c, r in cells)
            if len(cells) == 1:
                feats.add(("scalar-dep", s, *cells[0]))
            if len(cells) > 1 and ctx == "scalar":
                feats.add("range-in-scalar-context")
            for c, r in cells:
                v = book.raw(s, c, r)
                if isinstance(v, str) and not is_formula(v) and ctx == "scalar":
                    feats.add("text-input")
    elif k == "str":
        feats.add("text-literal")
    elif k == "err":
        feats.add("error-literal")
    elif k == "array":
        feats.add("array-literal")
    elif k in ("neg", "pct", "paren"):
        analyse_expr(book, sheet, node[1], feats, deps, ctx)
    elif k == "bin":
        op = node[1]
        if op == "&":
            feats.add("concat")
        if op in (" ", ","):
            feats.add("range-operator")
        if op == ":":
            feats.add("range-operator")
        if op in ("=", "<>") and any(x[0] == "str" for x in (node[2], node[3])):
            feats.add("text-compare")
            sub = set()
            for x in (node[2], node[3]):
                if x[0] != "str":
                    analyse_expr(book, sheet, x, sub, deps, "text")
            feats.update(sub - {"text-input"})
            return
        for x in node[2:]:
            analyse_expr(book, sheet, x, feats, deps, "scalar")
    elif k == "call":
        f, args = node[1], node[2]
        feats.add("fn:" + f)
        if f in VOLATILE:
            feats.add("volatile")
        for i, a in enumerate(args):
            if f in EXPAND_ALL or f in EXPAND_AFTER_FIRST and i >= 1 or f == "SUMPRODUCT" or f == "INDEX" and i == 0:
                c = "list"
            elif f not in SUPPORTED:
                c = "list"  # a function we would add decides itself what a range means
            else:
                c = "scalar"
            analyse_expr(book, sheet, a, feats, deps, c)


def tarjan(graph):
    index, low, stack, on, out, n = {}, {}, [], set(), [], [0]
    sys.setrecursionlimit(100000)

    def visit(v):
        index[v] = low[v] = n[0]
        n[0] += 1
        stack.append(v)
        on.add(v)
        for w in graph.get(v, ()):
            if w not in graph:
                continue
            if w not in index:
                visit(w)
                low[v] = min(low[v], low[w])
            elif w in on:
                low[v] = min(low[v], index[w])
        if low[v] == index[v]:
            comp = []
            while True:
                w = stack.pop()
                on.discard(w)
                comp.append(w)
                if w == v:
                    break
            out.append(comp)

    for v in graph:
        if v not in index:
            visit(v)
    return out


def blockers(feats, scenario, added=None):
    """Features that stop a cell converting in a scenario: a = today's function set and the translator,
    b = a + RECOMMENDED functions, c = b + cross-sheet refs prefixed, d = c + text features,
    e = d + circular references iterated.
    `added` replaces RECOMMENDED (used by the greedy ranking)."""
    added = (RECOMMENDED if scenario in "bcde" else set()) if added is None else added
    out = set()
    for f in feats:
        if f.startswith("fn:"):
            name = f[3:]
            if name in SUPPORTED or name in added:
                continue
            out.add(f)
        elif f in ("ref:cell", "ref:range", "ref:named-range"):
            continue
        elif f == "ref:cross-sheet" and scenario in "cde":
            continue
        elif f in TEXT_FEATURES | {"error-literal"} and scenario in "de":
            continue
        elif f == "circular" and scenario == "e":
            continue
        else:
            out.add(f)
    return out


def analyse_book(path):
    book = Book(path)
    cells = {}  # (sheet, col, row) -> dict
    for ws in book.wb.worksheets:
        for row in ws.iter_rows():
            for c in row:
                v = c.value
                if not is_formula(v):
                    continue
                key = (ws.title, c.column, c.row)
                feats, deps = set(), set()
                if isinstance(v, DataTableFormula):
                    feats.add("data-table")
                    text = "{=TABLE(...)}"
                else:
                    if isinstance(v, ArrayFormula):
                        feats.add("array-formula")
                        text = v.text
                    else:
                        text = v
                    try:
                        tree = parse(text)
                        analyse_expr(book, ws.title, tree, feats, deps)
                        if "fn:TABLE" in feats:
                            feats.add("data-table")
                    except (ParseError, IndexError, AttributeError, KeyError) as e:
                        feats.add("parse-error")
                        tree = None
                cached = book.cached(ws.title, c.column, c.row)
                if isinstance(cached, str):
                    feats.add("text-value")
                cells[key] = {"formula": text, "feats": feats, "deps": deps, "cached": cached}
    graph = {k: [d for d in v["deps"] if d in cells] for k, v in cells.items()}
    for comp in tarjan(graph):
        if len(comp) > 1 or comp[0] in graph[comp[0]]:
            for k in comp:
                cells[k]["feats"].add("circular")
    constants, scalar_constants = set(), set()
    for v in cells.values():
        for d in v["deps"]:
            if d not in cells and isinstance(book.raw(*d), (int, float, bool)):
                constants.add(d)
        for f in [f for f in v["feats"] if isinstance(f, tuple)]:
            v["feats"].discard(f)
            if f[1:] not in cells and isinstance(book.raw(*f[1:]), (int, float, bool)):
                scalar_constants.add(f[1:])
    book.scalar_constants = scalar_constants
    return book, cells, constants


def transitive_ok(cells, scenario):
    ok = {}

    def go(k):
        if k in ok:
            return ok[k]
        ok[k] = scenario == "e"  # cycles are blocked unless iterated
        good = not blockers(cells[k]["feats"], scenario) and all(go(d) for d in cells[k]["deps"] if d in cells)
        ok[k] = good
        return good

    for k in cells:
        go(k)
    return ok


def measure(paths):
    total = {"workbooks": 0, "formula_cells": 0, "constants": 0}
    per_book, fn_hist, ref_hist, feat_hist = [], Counter(), Counter(), Counter()
    blocker_hist = {s: Counter() for s in "abcde"}
    sole_missing = Counter()  # cells whose only blocker in scenario c (ignoring b's additions) is this
    all_cells = []
    for p in paths:
        book, cells, constants = analyse_book(p)
        row = {"workbook": Path(p).name, "formula_cells": len(cells), "constants_referenced": len(constants),
               "constants_referenced_as_single_cells": len(book.scalar_constants)}
        blk = Counter()
        for k, v in cells.items():
            for f in v["feats"]:
                if f.startswith("fn:"):
                    fn_hist[f[3:]] += 1
                elif f.startswith("ref:"):
                    ref_hist[f[4:]] += 1
                else:
                    feat_hist[f] += 1
            for b in blockers(v["feats"], "a"):
                blk[b] += 1
            for s in "abcde":
                blocker_hist[s].update(blockers(v["feats"], s))
            bc = {b for b in blockers(v["feats"], "a") if b != "ref:cross-sheet"}
            if len(bc) == 1:
                sole_missing[next(iter(bc))] += 1
            all_cells.append(v)
        for s in "abcde":
            loc = sum(1 for v in cells.values() if not blockers(v["feats"], s))
            tr = transitive_ok(cells, s)
            row[f"local_{s}"] = loc
            row[f"transitive_{s}"] = sum(tr.values())
        row["top_blockers"] = blk.most_common(5)
        per_book.append(row)
        total["workbooks"] += 1
        total["formula_cells"] += len(cells)
        total["constants"] += len(constants)
        total["constants_single_cell"] = total.get("constants_single_cell", 0) + len(book.scalar_constants)
        for s in "abcde":
            total[f"local_{s}"] = total.get(f"local_{s}", 0) + row[f"local_{s}"]
            total[f"transitive_{s}"] = total.get(f"transitive_{s}", 0) + row[f"transitive_{s}"]
        print(f"{row['workbook']}: {len(cells)} cells", file=sys.stderr)
    # greedy ranking of missing functions by cells unlocked (on top of cross-sheet + text support)
    missing = {f for f in fn_hist if f not in SUPPORTED}
    added, ranking = set(), []
    while True:
        def unlocked(extra):
            n = 0
            for v in all_cells:
                n += not blockers(v["feats"], "d", extra)
            return n
        base = unlocked(added)
        best = max(((unlocked(added | {f}) - base, f) for f in missing - added), default=(0, None))
        if best[0] <= 0:
            break
        added.add(best[1])
        ranking.append({"function": best[1], "cells_unlocked": best[0], "cells_using": fn_hist[best[1]]})
    return {
        "supported_functions": sorted(SUPPORTED),
        "recommended_additions": sorted(RECOMMENDED),
        "total": total,
        "per_workbook": per_book,
        "functions": [{"function": f, "cells": n, "supported": f in SUPPORTED} for f, n in fn_hist.most_common()],
        "reference_kinds": dict(ref_hist.most_common()),
        "features": dict(feat_hist.most_common()),
        "blocker_cells_per_scenario": {s: dict(h.most_common()) for s, h in blocker_hist.items()},
        "sole_blocker_scenario_a": dict(sole_missing.most_common(25)),
        "greedy_function_ranking": ranking,
    }


# ---------------------------------------------------------------- translator


def slug(text):
    s = re.sub(r"[^A-Za-z0-9]+", "_", str(text)).strip("_").lower()[:40].strip("_")
    if not s or not (s[0].isalpha() or s[0] == "_"):
        s = "n_" + s
    if re.fullmatch(r"[a-z]{1,3}\d+", s) or s in ("true", "false"):
        s = s + "_"
    return s


def a1(c, r):
    return f"{get_column_letter(c)}{r}"


class Untranslatable(Exception):
    pass


class Translator:
    """Cell graph -> 8ball model for the closure of some output cells (scenario c minus RECOMMENDED: only
    today's functions; cross-sheet refs become sheet-prefixed names)."""

    def __init__(self, book, cells, main_sheet):
        self.book, self.cells, self.main = book, cells, main_sheet
        self.names, self.used = {}, set()
        self.def_names = {}
        for low, (orig, attr) in book.names.items():
            res = resolve(book, main_sheet, attr, set()) if "!" in attr else None
            if res and len(res[1]) == 1:
                self.def_names[(res[0], *res[1][0])] = orig

    def label(self, key):
        s, c, r = key
        for cc in range(c - 1, 0, -1):
            v = self.book.raw(s, cc, r)
            if isinstance(v, str) and not is_formula(v) and v.strip() and not re.fullmatch(r"[\W\d_]+", v):
                return v
        return None

    def name(self, key):
        if key in self.names:
            return self.names[key]
        s, c, r = key
        base = self.def_names.get(key)
        if base is None:
            lab = self.label(key)
            base = slug(lab) if lab else slug(f"{s}_{a1(c, r)}")
        if s != self.main and key not in self.def_names:
            base = slug(s)[:12] + "_" + base
        n = base
        if n.lower() in self.used:
            n = f"{base}_{a1(c, r).lower()}"
        self.used.add(n.lower())
        self.names[key] = n
        return n

    def ref_keys(self, sheet, text):
        res = resolve(self.book, sheet, text, kinds := set())
        bad = kinds - {"cell", "range", "named-range", "cross-sheet"}
        if res is None or bad:
            raise Untranslatable(f"reference {text} ({', '.join(sorted(kinds))})")
        return [(res[0], c, r) for c, r in res[1]]

    def listed(self, sheet, node):
        """An aggregate argument: a range expands to its numeric/formula cells."""
        if node[0] == "ref":
            keys = self.ref_keys(sheet, node[1])
            if len(keys) > 1:
                keep = [k for k in keys if k in self.cells or isinstance(self.book.raw(*k), (int, float, bool))]
                for k in keep:
                    self.need.add(k)
                return [self.name(k) for k in keep]
        return [self.emit(sheet, node)]

    def emit(self, sheet, node, parent=None):
        k = node[0]
        if k == "num":
            return node[1]
        if k == "bool":
            return node[1]
        if k == "ref":
            keys = self.ref_keys(sheet, node[1])
            if len(keys) != 1:
                raise Untranslatable(f"range {node[1]} outside an aggregate")
            self.need.add(keys[0])
            return self.name(keys[0])
        if k == "paren":
            return "(" + self.emit(sheet, node[1]) + ")"
        if k == "neg":
            inner = self.emit(sheet, node[1], "neg")
            return f"(-{inner})" if parent == "^" else f"-{inner}"
        if k == "pct":
            return self.emit(sheet, node[1], "pct") + "%"
        if k == "bin" and node[1] in ("=", "<>") and {node[2][0], node[3][0]} == {"ref", "str"}:
            # a text switch cell ("Yes"/"No") compared with a literal becomes a boolean input
            ref, lit = (node[2], node[3]) if node[2][0] == "ref" else (node[3], node[2])
            keys = self.ref_keys(sheet, ref[1])
            raw = self.book.raw(*keys[0])
            if len(keys) != 1 or keys[0] in self.cells or not isinstance(raw, str):
                raise Untranslatable("text comparison")
            n = f"{self.name(keys[0])}_is_{slug(lit[1])}"
            self.switches[n] = raw.strip().lower() == lit[1].strip().lower()
            return n if node[1] == "=" else f"NOT({n})"
        if k == "bin":
            op = node[1]
            if op not in ("^", "*", "/", "+", "-", "=", "<>", "<", ">", "<=", ">="):
                raise Untranslatable(f"operator {op!r}")
            l, r = self.emit(sheet, node[2], op), self.emit(sheet, node[3], op)
            # parenthesise nested binaries so precedence never depends on the target parser
            l = f"({l})" if node[2][0] == "bin" else l
            r = f"({r})" if node[3][0] == "bin" else r
            return f"{l} {op} {r}" if op not in ("^",) else f"{l}^{r}"
        if k == "empty":
            return "0"
        if k == "call":
            f, args = node[1], node[2]
            if f not in SUPPORTED:
                raise Untranslatable(f"function {f}")
            if f == "SUMPRODUCT":
                cols = [self.listed(sheet, a) for a in args]
                if len({len(c) for c in cols}) != 1:
                    raise Untranslatable("SUMPRODUCT of ranges with blanks")
                return "(" + " + ".join("*".join(t) for t in zip(*cols)) + ")"
            if f == "INDEX":
                items = self.listed(sheet, args[0])
                if len(args) == 2:
                    return f"CHOOSE({self.emit(sheet, args[1])}, {', '.join(items)})"
                raise Untranslatable("INDEX with row and column")
            if f == "IRR" and len(args) == 2:
                args = args[:1]  # the guess only seeds the solver
            out = []
            for i, a in enumerate(args):
                if f in EXPAND_ALL or f in EXPAND_AFTER_FIRST and i >= 1:
                    out += self.listed(sheet, a)
                else:
                    out.append(self.emit(sheet, a))
            return f"{f}({', '.join(out)})"
        raise Untranslatable(f"{k} value")

    def model(self, outputs, title):
        self.need, self.switches = set(), {}
        formulas, inputs, report = {}, {}, []
        todo, seen = list(outputs), set()
        for o in outputs:
            self.name(o)
        while todo:
            key = todo.pop()
            if key in seen:
                continue
            seen.add(key)
            if key in self.cells:
                v = self.cells[key]
                try:
                    if "circular" in v["feats"]:
                        raise Untranslatable("circular reference")
                    self.need = set()
                    expr = self.emit(key[0], parse(v["formula"]))
                    formulas[self.name(key)] = expr
                    todo += sorted(self.need)
                except Untranslatable as e:
                    report.append({"cell": f"{key[0]}!{a1(*key[1:])}", "formula": v["formula"], "reason": str(e)})
            else:
                raw = self.book.raw(*key)
                if raw is None:
                    inputs[self.name(key)] = 0  # Excel reads a blank cell as 0
                elif isinstance(raw, bool):
                    inputs[self.name(key)] = raw
                elif isinstance(raw, (int, float)):
                    inputs[self.name(key)] = raw
                else:
                    report.append({"cell": f"{key[0]}!{a1(*key[1:])}", "formula": repr(raw),
                                   "reason": "text constant used in a formula"})
        inputs.update(self.switches)
        grid = {a1(c, r): n for (s, c, r), n in self.names.items() if s == self.main and n in {**formulas, **inputs}}
        m = {
            "schema": "8ball/v0",
            "name": title,
            "settings": {"trials": 10, "sampling": "monte_carlo"},
            "inputs": dict(sorted(inputs.items())),
            "formulas": formulas,
            "outputs": {self.names[o]: {} for o in outputs},
            "grid": {"sheet": self.main, "cells": dict(sorted(grid.items(), key=lambda x: (int(re.sub(r'\D', '', x[0])), x[0])))},
            "meta": {"created_by": "human", "tags": ["e15-spike"]},
        }
        return m, report


def translate(path, targets, preset_names=None):
    """`preset_names` ({"A1": name} on the first target's sheet) are names the user gives cells, e.g. when
    marking them uncertain."""
    book, cells, _ = analyse_book(path)
    keys = []
    for t in targets:
        s, ref = t.rsplit("!", 1)
        c, r = cell_range(ref)[0]
        keys.append((s, c, r))
    tr = Translator(book, cells, keys[0][0])
    for ref, n in (preset_names or {}).items():
        tr.names[(keys[0][0], *cell_range(ref)[0])] = n
        tr.used.add(n.lower())
    return tr.model(keys, Path(path).stem), {k: book.cached(*k) for k in keys}, tr


# ---------------------------------------------------------------- fixtures (Futura, Vision round trip)

# formula/input nodes the templates do not place on the grid get these cells
EXTRA_CELLS = {
    "futura-apartments": {"revenue": "C6"},
    "vision-research": {"cure_threshold": "C12", "nearsighted_now": "C14"},
}
# value typed into an uncertain cell (what the workbook shows before the user marks it uncertain)
BASE_VALUES = {"units_rented": 35, "operating_costs": 15000, "testing_costs": 4, "marketing_costs": 16,
               "patients_cured": 25, "growth_rate": 0.02, "market_penetration": 0.08}


def name_to_cells(expr, cellof):
    return re.sub(r"\b[A-Za-z_][A-Za-z0-9_]*\b(?!\s*\()", lambda m: cellof.get(m.group(0), m.group(0)), expr)


def build_fixture(template):
    t = yaml.safe_load((REPO / "templates" / f"{template}.8ball.yaml").read_text())
    cellof = {**t["grid"]["cells"]}
    cellof = {v: k for k, v in cellof.items()} | EXTRA_CELLS.get(template, {})
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = t["grid"]["sheet"]
    ws["B2"] = t["name"]
    labels = {n: (spec.get("label") if isinstance(spec, dict) else None) for sec in ("assumptions",)
              for n, spec in t.get(sec, {}).items()}
    for name, cell in cellof.items():
        lab = labels.get(name) or t.get("outputs", {}).get(name, {}).get("label") or name.replace("_", " ").capitalize()
        row = int(re.sub(r"\D", "", cell))
        ws.cell(row, 2).value = lab
        if name in t.get("inputs", {}):
            ws[cell] = t["inputs"][name]
        elif name in t.get("assumptions", {}):
            ws[cell] = BASE_VALUES[name]
        else:
            ws[cell] = "=" + name_to_cells(t["formulas"][name], cellof)
    out = SPIKE / "fixtures" / f"{template}.xlsx"
    out.parent.mkdir(exist_ok=True)
    wb.save(out)
    return t, cellof, out


def round_trip(template):
    """Import the rebuilt workbook, then re-mark the template's uncertain cells: same name (sampling streams
    are keyed by name), same distribution."""
    t, cellof, xlsx = build_fixture(template)
    sheet = t["grid"]["sheet"]
    targets = [f"{sheet}!{cellof[o]}" for o in t["outputs"]]
    marked = {cellof[n]: n for n in t["assumptions"]}
    (m, report), _, tr = translate(xlsx, targets, marked)
    by_cell = {a1(c, r): n for (s, c, r), n in tr.names.items()}
    assumptions = {}
    for n, spec in t["assumptions"].items():
        m["inputs"].pop(n)
        # a distribution parameter naming another node points at that node's cell
        for ref in set(re.findall(r"[A-Za-z_]\w*", yaml.safe_dump(spec["dist"]))) & set(cellof) - {n}:
            if cellof[ref] not in by_cell:
                key = (sheet, *cell_range(cellof[ref])[0])
                by_cell[cellof[ref]] = m["grid"]["cells"][cellof[ref]] = tr.name(key)
                m["inputs"][tr.name(key)] = tr.book.raw(*key)
        rename = {k: by_cell[c] for k, c in cellof.items() if c in by_cell}
        assumptions[n] = yaml.safe_load(name_to_cells(yaml.safe_dump(spec), rename))
    rename = {k: by_cell[c] for k, c in cellof.items() if c in by_cell}
    m["settings"] = t["settings"]
    m["outputs"] = {rename[o]: spec for o, spec in t["outputs"].items()}
    order = ["schema", "name", "settings", "inputs"]
    m = {k: m[k] for k in order} | {"assumptions": assumptions} | {k: v for k, v in m.items() if k not in order}
    return m, report, rename


# key output cells of Damodaran valuation sheets (label in the same row)
CHECKS = {
    "capbudg": ["CapBudgWS!C54", "CapBudgWS!C55"],  # NPV, IRR
    "fcff3st": ["Sheet1!C68"],  # value of equity per share
    "valenh": ["XMultFCFF!C35"],  # value of firm
    "synergyvaluation": ["Sheet1!B38"],  # value of synergy
    "distress": ["Sheet1!D37"],  # probability of distress over 5 years
    "lboval": ["Sheet1!L76"],  # terminal value of equity
    "fcffst": ["NewFCFFStableGrowth!F61"],  # value of firm
    "eqmult": ["Sheet1!D27"],  # value of equity
}
RUN = os.environ.get("EIGHTBALL_RUN", "cargo run -q -p eightball-cli --").split()


def check(xlsx_dir, out_dir):
    """Translate each CHECKS sheet, run it deterministically and compare with Excel's cached values."""
    rows = []
    for wb, targets in CHECKS.items():
        (m, report), cached, _ = translate(Path(xlsx_dir) / f"{wb}.xlsx", targets)
        row = {"workbook": wb, "formulas": len(m["formulas"]), "inputs": len(m["inputs"]),
               "unconverted": report, "outputs": []}
        rows.append(row)
        if report:
            continue
        path = Path(out_dir) / f"{wb}.8ball.yaml"
        write_yaml(m, path)
        r = subprocess.run(RUN + ["run", str(path), "--seed", "1", "--json"], capture_output=True, text=True)
        if r.returncode:
            row["error"] = r.stdout[-500:] + r.stderr[-500:]
            continue
        res = {o["name"]: o["summary"]["min"] for o in json.loads(r.stdout)["outputs"]}
        for (s, c, rr), excel in cached.items():
            name = [n for n in m["outputs"]][list(cached).index((s, c, rr))]
            got = res[name]
            rel = abs(got - excel) / abs(excel) if excel else abs(got)
            row["outputs"].append({"cell": f"{s}!{a1(c, rr)}", "name": name, "eightball": got, "excel_cached": excel,
                                   "relative_error": rel, "match_1e9": rel <= 1e-9})
    return rows


def write_yaml(m, path):
    path.write_text(yaml.safe_dump(m, sort_keys=False, allow_unicode=True))


def main():
    cmd = sys.argv[1]
    if cmd == "measure":
        json.dump(measure(sys.argv[2:]), sys.stdout, indent=1, default=str)
    elif cmd == "fixtures":
        for tpl in ("futura-apartments", "vision-research"):
            m, report, rename = round_trip(tpl)
            out = SPIKE / "fixtures" / f"{tpl}.roundtrip.8ball.yaml"
            write_yaml(m, out)
            print(json.dumps({"template": tpl, "model": str(out.relative_to(REPO)), "report": report,
                              "names": rename}))
    elif cmd == "check":
        json.dump(check(sys.argv[2], sys.argv[3]), sys.stdout, indent=1, default=str)
    elif cmd == "translate":
        (m, report), cached, _ = translate(sys.argv[2], sys.argv[3:])
        m["meta"]["conversion_report"] = report
        m["meta"]["cached_values"] = {f"{s}!{a1(c, r)}": v for (s, c, r), v in cached.items()}
        print(yaml.safe_dump(m, sort_keys=False, allow_unicode=True))
    else:
        sys.exit(f"unknown command {cmd}")


if __name__ == "__main__":
    main()
