import ast
import io
import pathlib
import re
import tokenize
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]

EXCLUDED_DIRS = frozenset({
    ".git", ".worktrees", ".claude", "target", "__pycache__", "node_modules",
})

SPDX_MARKER = "SPDX-License-Identifier"
DOCKER_SYNTAX_RE = re.compile(r"^#\s*syntax\s*=")
LINT_DIRECTIVE_RE = {
    "shell": re.compile(r"^\s*#\s*shellcheck\s+\S"),
    "dockerfile": re.compile(r"^\s*#\s*hadolint\s+\S"),
}
PINNED_ACTION_MARKER_RE = re.compile(
    r"^\s*(-\s+)?uses\s*:\s*\S+@[0-9a-f]{40}\s+#\s*v\d+(\.\d+)*\s*$"
)
SHELL_OPERATORS = frozenset(";|&()")


def kind_of(path):
    name = path.name
    if path.suffix == ".rs":
        return "rust"
    if path.suffix == ".py":
        return "python"
    if path.suffix == ".toml":
        return "toml"
    if path.suffix in (".yaml", ".yml"):
        return "yaml"
    if path.suffix == ".sh":
        return "shell"
    if path.suffix == ".env":
        return "shell"
    if name == "justfile":
        return "shell"
    if name == "Dockerfile" or name.startswith("Dockerfile."):
        return "dockerfile"
    if name in (".gitignore", ".dockerignore"):
        return "ignore"
    return None


def source_files():
    found = []
    for path in sorted(ROOT.rglob("*")):
        rel = path.relative_to(ROOT)
        if any(part in EXCLUDED_DIRS for part in rel.parts[:-1]):
            continue
        if not path.is_file():
            continue
        kind = kind_of(path)
        if kind is not None:
            found.append((rel.as_posix(), kind, path))
    return found


def python_comments(text):
    lines = set()
    tokens = tokenize.generate_tokens(io.StringIO(text).readline)
    for tok in tokens:
        if tok.type != tokenize.COMMENT:
            continue
        row, col = tok.start
        if row == 1 and col == 0 and tok.string.startswith("#!"):
            continue
        lines.add(row)
    tree = ast.parse(text)
    owners = [tree] + [
        node for node in ast.walk(tree)
        if isinstance(node, (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef))
    ]
    for owner in owners:
        body = owner.body
        if not body:
            continue
        first = body[0]
        if (isinstance(first, ast.Expr)
                and isinstance(first.value, ast.Constant)
                and isinstance(first.value.value, str)):
            lines.update(range(first.lineno, first.end_lineno + 1))
    return sorted(lines)


def _is_ident(ch):
    return ch.isalnum() or ch == "_"


def rust_comments(text):
    lines = set()
    i = 0
    n = len(text)
    line = 1

    def advance(count):
        nonlocal i, line
        for _ in range(count):
            if i < n and text[i] == "\n":
                line += 1
            i += 1

    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ""
        if ch == "/" and nxt == "/":
            lines.add(line)
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "/" and nxt == "*":
            depth = 0
            while i < n:
                if text.startswith("/*", i):
                    depth += 1
                    lines.add(line)
                    advance(2)
                elif text.startswith("*/", i):
                    depth -= 1
                    lines.add(line)
                    advance(2)
                    if depth == 0:
                        break
                else:
                    if not text[i].isspace():
                        lines.add(line)
                    advance(1)
            continue
        prev = text[i - 1] if i > 0 else ""
        if ch in "rb" and not _is_ident(prev):
            j = i + 1
            if ch == "b" and j < n and text[j] == "r":
                j += 1
            if ch == "r" or j == i + 2:
                k = j
                while k < n and text[k] == "#":
                    k += 1
                if k < n and text[k] == '"':
                    closer = '"' + "#" * (k - j)
                    end = text.find(closer, k + 1)
                    end = n if end < 0 else end + len(closer)
                    advance(end - i)
                    continue
        if ch == '"':
            advance(1)
            while i < n and text[i] != '"':
                advance(2 if text[i] == "\\" else 1)
            advance(1)
            continue
        if ch == "'":
            if nxt == "\\":
                end = text.find("'", i + 3)
                end = n if end < 0 else end + 1
                advance(end - i)
                continue
            if i + 2 < n and text[i + 2] == "'":
                advance(3)
                continue
        advance(1)
    return sorted(lines)


def hash_comments(text, kind):
    lines = set()
    quote = None
    for row, raw in enumerate(text.splitlines(), start=1):
        if row == 1 and raw.startswith("#!"):
            continue
        i = 0
        n = len(raw)
        while i < n:
            ch = raw[i]
            if quote is not None:
                if kind == "toml" and len(quote) == 3:
                    if raw.startswith(quote, i):
                        quote = None
                        i += 3
                        continue
                    if quote == '"""' and ch == "\\":
                        i += 2
                        continue
                    i += 1
                    continue
                if ch == "\\" and quote == '"':
                    i += 2
                    continue
                if ch == quote:
                    quote = None
                i += 1
                continue
            prev = raw[i - 1] if i > 0 else " "
            if ch == "#":
                if (kind == "toml" or prev.isspace()
                        or (kind == "shell" and prev in SHELL_OPERATORS)):
                    lines.add(row)
                    break
                i += 1
                continue
            if ch in "'\"":
                if kind == "toml" and raw.startswith(ch * 3, i):
                    quote = ch * 3
                    i += 3
                    continue
                if kind == "yaml" and not (prev.isspace() or prev in ":[{,-"):
                    i += 1
                    continue
                quote = ch
                i += 1
                continue
            if ch == "\\" and kind == "shell":
                i += 2
                continue
            i += 1
        if quote is not None and kind in ("toml", "yaml") and len(quote) == 1:
            quote = None
    return sorted(lines)


def ignore_comments(text):
    return [
        row for row, raw in enumerate(text.splitlines(), start=1)
        if raw.startswith("#")
    ]


def raw_comment_lines(text, kind):
    if kind == "python":
        return python_comments(text)
    if kind == "rust":
        return rust_comments(text)
    if kind == "ignore":
        return ignore_comments(text)
    if kind == "dockerfile":
        return hash_comments(text, "shell")
    return hash_comments(text, kind)


def allowed(raw, kind, row):
    if SPDX_MARKER in raw:
        return True
    lint = LINT_DIRECTIVE_RE.get(kind)
    if lint is not None and lint.match(raw):
        return True
    if kind == "yaml" and PINNED_ACTION_MARKER_RE.match(raw):
        return True
    return (kind == "dockerfile" and row == 1
            and DOCKER_SYNTAX_RE.match(raw) is not None)


def comment_lines(text, kind):
    source = text.splitlines()
    return [
        row for row in raw_comment_lines(text, kind)
        if not allowed(source[row - 1], kind, row)
    ]


class TestDetectors(unittest.TestCase):
    def test_rust_line_and_doc_comments(self):
        text = "//! crate\n/// item\nfn f() {} // tail\nlet x = 1;\n"
        self.assertEqual(rust_comments(text), [1, 2, 3])

    def test_rust_block_comment_spans_lines(self):
        text = "let a = 1; /* one\n two /* nested */\n three */ let b = 2;\nlet c;\n"
        self.assertEqual(rust_comments(text), [1, 2, 3])

    def test_rust_strings_are_not_comments(self):
        text = (
            'let u = "https://x/y";\n'
            'let s = "a \\" // b";\n'
            'let r = r#"\n# t = "//"\n/* x */\n"#;\n'
            "let c = '/';\n"
            "fn g<'a>(v: &'a str) -> &'a str { v }\n"
            "let q = '\\'';\n"
            'let b = b"//";\n'
        )
        self.assertEqual(rust_comments(text), [])

    def test_python_comments_and_docstrings(self):
        text = (
            "#!/usr/bin/env python3\n"
            '"""module."""\n'
            "x = '#not' # yes\n"
            "def f():\n"
            '    """doc\n    more."""\n'
            "    return '# no'\n"
        )
        self.assertEqual(python_comments(text), [2, 3, 5, 6])

    def test_shell_comments(self):
        text = (
            "#!/usr/bin/env bash\n"
            "# head\n"
            'echo "a # b" \'c # d\' ${#x} $#\n'
            "run # tail\n"
            "echo it\\'s # x\n"
        )
        self.assertEqual(hash_comments(text, "shell"), [2, 4, 5])

    def test_shell_comment_after_operator(self):
        text = "a;# x\nb |# x\n(# x\n)\nc &&# x\n"
        self.assertEqual(hash_comments(text, "shell"), [1, 2, 3, 5])

    def test_yaml_comments(self):
        text = (
            "a: b # c\n"
            "d: \"e # f\"\n"
            "g: it's here\n"
            "h: x#y\n"
            "  # i\n"
        )
        self.assertEqual(hash_comments(text, "yaml"), [1, 5])

    def test_toml_comments(self):
        text = (
            "# head\n"
            'a = "x # y"\n'
            "b = 'p#q'#c\n"
            'd = """\n# not\n"""\n'
            "e = 1\n"
        )
        self.assertEqual(hash_comments(text, "toml"), [1, 3])

    def test_toml_draft_marker_is_a_comment(self):
        text = "# 草稿：待 multi_run#41 決定\nx = 1\n"
        self.assertEqual(comment_lines(text, "toml"), [1])

    def test_shellcheck_directive_allowed(self):
        text = "#!/bin/sh\n# shellcheck disable=SC1091\n. ./x\n# note\n"
        self.assertEqual(comment_lines(text, "shell"), [4])

    def test_hadolint_directive_allowed(self):
        text = "FROM x\n# hadolint ignore=DL3008\nRUN apt-get install -y y\n# note\n"
        self.assertEqual(comment_lines(text, "dockerfile"), [4])

    def test_sha_pinned_action_version_marker_allowed(self):
        sha = "53165ef7e734c5c07cb06b3c8e7b647c5aa16db3"
        text = (
            f"      - uses: a/b@{sha} # v4\n"
            f"        uses: a/b@{sha} # v4.1.0\n"
        )
        self.assertEqual(comment_lines(text, "yaml"), [])

    def test_version_marker_needs_sha_pinned_action(self):
        sha = "53165ef7e734c5c07cb06b3c8e7b647c5aa16db3"
        text = (
            "      - uses: a/b@v4 # note\n"
            "      - uses: a/b@v4 # v4\n"
            f"      - uses: a/b@{sha} # note\n"
            "    timeout-minutes: 20 # v4\n"
        )
        self.assertEqual(comment_lines(text, "yaml"), [1, 2, 3, 4])

    def test_dockerfile_syntax_directive_allowed(self):
        text = "# syntax=docker/dockerfile:1\n# note\nFROM x\n"
        self.assertEqual(comment_lines(text, "dockerfile"), [2])
        self.assertEqual(comment_lines(text, "shell"), [1, 2])

    def test_dockerfile_syntax_directive_only_on_first_line(self):
        text = "FROM x\n# syntax=docker/dockerfile:1\n"
        self.assertEqual(comment_lines(text, "dockerfile"), [2])

    def test_spdx_line_allowed(self):
        rust = "// SPDX-License-Identifier: Apache-2.0\n// note\nfn f() {}\n"
        self.assertEqual(comment_lines(rust, "rust"), [2])
        python = "# SPDX-License-Identifier: Apache-2.0\n# note\n"
        self.assertEqual(comment_lines(python, "python"), [2])

    def test_ignore_file_comments(self):
        text = "# head\ntarget/\n\\#literal\na#b\n"
        self.assertEqual(comment_lines(text, "ignore"), [1])


class TestNoComments(unittest.TestCase):
    def test_scans_known_sources(self):
        rels = {rel for rel, _, _ in source_files()}
        for expected in ("justfile", "e2e/Dockerfile", "e2e/core/src/lib.rs",
                         ".github/workflows/ci.yaml", ".multi.toml",
                         ".gitignore", "e2e/.gitignore", "e2e/.dockerignore",
                         "versions/dev.env", "e2e/Cargo.toml",
                         "tests/structure/test_no_comments.py"):
            self.assertIn(expected, rels)
        self.assertNotIn("e2e/Cargo.lock", rels)
        self.assertFalse(any(rel.startswith("e2e/target/") for rel in rels))

    def test_sources_have_no_comments(self):
        offenders = []
        for rel, kind, path in source_files():
            text = path.read_text(encoding="utf-8")
            lines = comment_lines(text, kind)
            offenders.extend(f"{rel}:{row}" for row in lines)
        self.assertEqual(
            offenders, [],
            "comments found (path:line):\n" + "\n".join(offenders),
        )


if __name__ == "__main__":
    unittest.main()
