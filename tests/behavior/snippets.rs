//! Code for the custom rules that is too much for the examples in their rule files.

/// Where the code goes, the id the rule is reported under, and the code. The rule has to report every line below a
/// `# reported` or `// reported` comment, every line that ends with one, and no other line.
pub const SNIPPETS: [(&str, &str, &str); 20] = [
    (
        "src/files.py",
        "no-check-then-open",
        r##"def one_line(path):
    # reported
    return path.read_text() if path.exists() else ""


def one_line_the_other_way(path):
    # reported
    return "" if not path.exists() else path.read_text()


def joined(path):
    if path.exists() and path.stat().st_size:
        # reported
        return path.read_text()


def joined_over_lines(path, text):
    if (
        text
        and path.is_file()
    ):
        # reported
        return path.read_bytes()


def second_branch(path, text):
    if text:
        return text
    elif path.exists():
        # reported
        return path.read_text()


def other_branch(path):
    if not path.exists():
        text = ""
    else:
        # reported
        text = path.read_text()
    return text


def deeper(path, names):
    if os.path.exists(path):
        for name in names:
            # reported
            with open(path) as file:
                return file.read(name)


def second_of_two(first, second):
    if first.exists() and second.exists():
        # reported
        return second.read_text()


def leaves_first(path, text):
    if not text or not path.exists():
        return ""
    # reported
    return open(path, encoding="ascii").read()


def leaves_a_round(paths):
    for path in paths:
        if not os.path.isfile(path):
            continue
        # reported
        with open(path, "r+") as file:
            file.truncate()


def removes(path):
    if path.exists():
        # reported
        path.unlink()


def writes(path):
    """Writing creates a missing file, so here the check decides something."""
    if path.exists():
        path.write_text("updated")
        path.write_bytes(b"updated")
        path.open("a").write("more")
        path.open(mode="w").write("more")
        with open(path, "wb") as file:
            file.write(b"more")


def writes_after_leaving(path):
    if not path.exists():
        return
    path.write_text("updated")


def another_file(notes, marker):
    if marker.exists():
        return notes.read_text()
"##,
    ),
    (
        "src/properties.py",
        "no-constant-properties",
        r##"class Shape:
    @property
    # reported
    def below_zero(self):
        return -1

    @functools.cached_property
    # reported
    def names(self):
        return ("a", ("b", 2))

    @property
    # reported
    def nothing(self):
        """Return nothing."""
        return None

    @property
    # reported
    def height(self):
        return 90

    @property
    def width(self):
        return 90

    @width.setter
    def width(self, value):
        raise ValueError(value)

    @property
    @abstractmethod
    def sides(self):
        return 0

    @property
    def flipped(self):
        return -self.x

    @property
    def pair(self):
        return (self.x, 1)

    @property
    def label(self):
        return f"at {self.x}"


class Color(str, enum.Enum):
    RED = "red"

    @property
    def is_color(self):
        """A class attribute would be another member."""
        return True


class Dog(Animal):
    @property
    # reported
    def sound(self):
        return "woof"
"##,
    ),
    (
        "src/names.py",
        "no-dunder-all",
        r##"# reported
__all__ = ["a"]
# reported
__all__ += ["b"]
# reported
__all__: list[str] = ["c"]
names = other.__all__
"##,
    ),
    (
        "src/package/__init__.py",
        "no-private-imports",
        r##"from . import _core
from ._core import run
from .._shared.names import clean
from pkg import __version__
from pkg import name as _alias
from gettext import gettext as _
import numpy as _np

# reported
from ._core import _hidden
# reported
from .public import _hidden as hidden
# reported
from pkg import _private
# reported
from pkg._internal import thing
# reported
import pkg._internal
# reported
import _thread as threads
"##,
    ),
    (
        "src/types.py",
        "no-type-escapes",
        r##"from ctypes import cast
import typing
import typing as t
import typing_extensions
import typing_extensions as extra

# reported
from typing import TYPE_CHECKING as CHECKING
# reported
from typing_extensions import cast as convert

# reported
a = typing.cast(int, 1)
# reported
b = t.cast(int, 1)
# reported
c = typing_extensions.cast(int, 1)
# reported
d = extra.cast
# reported
if t.TYPE_CHECKING:
    import json

e = cast(1, 2)
f = column.cast(int)
"##,
    ),
    (
        "src/tensors.py",
        "no-type-escapes",
        r##"t = load()
column = t.cast(int)
"##,
    ),
    (
        "src/wrappers.py",
        "no-pass-through-wrappers-python",
        r##"# reported
def plain(text):
    return loads(text)


# reported
def dotted(text: str) -> object:
    """Read it."""
    return json.loads(text)


# reported
async def waits(text):
    return await load(text)


# reported
async def waits_with_two(text, name: str):
    return await load(text, name)


class Tree:
    """Python itself calls these methods."""

    def __iter__(self):
        return walk(self)

    def __eq__(self, other):
        return same(self, other)


def slug(words):
    return "-".join(words)


def fresh(text):
    return Parser().parse(text)


def swapped(first, second):
    return join(second, first)


def with_a_default(text, strict=True):
    return loads(text, strict)


def twice(text):
    return clean(clean(text))


@cache
def remembered(text):
    return loads(text)
"##,
    ),
    (
        "src/comments.py",
        "suppression-reason-python",
        r##"text = "# noqa"
# reported
import a  # noqa
# reported
import b  # noqa: F401
# reported
import c  # noqa: F401 ( )
# reported
# ruff: noqa: F401
# reported
# flake8: noqa
# reported
# ruff: ignore[F401]
# reported
# ruff: disable[F401] ( )
# reported
# ruff: file-ignore[F401]
# reported
# isort: skip_file
# reported
# isort: off
# reported
# ruff: isort: skip_file
# reported
# ruff:isort:off
# reported
# yapf: disable
# reported
# fmt: off
# reported
d = 1  # fmt: skip
# reported
e = 1  # fmt: skip #
# reported
f: int = "f"  # ty: ignore
# reported
g: int = "g"  # ty: ignore[invalid-assignment] ( )
# reported
h: int = "h"  # type: ignore[assignment] (kept for callers)
# reported
# ast-grep-ignore: no-dunder-all
# reported
# ast-grep-ignore: no-dunder-all ( )

import i  # noqa: F401, E402 (kept for callers)
# ruff: noqa: F401 (kept for callers)
# ruff: disable[F401] (kept for callers)
# ruff: file-ignore[F401] (kept for callers)
j: int = "j"  # ty: ignore[invalid-assignment] (kept for callers)
k = 1  # fmt: skip # a table
# ast-grep-ignore: no-dunder-all (kept for callers)
"##,
    ),
    (
        "src/stub.pyi",
        "suppression-reason-python",
        r##"# reported
import os  # noqa
# reported
limit: int = "none"  # type: ignore
"##,
    ),
    (
        "src/comments.ts",
        "suppression-reason-typescript",
        r##"const text = "// @ts-ignore"
// reported
// @ts-ignore
// reported
//@ts-ignore the old API
// reported
/// @ts-ignore
// reported
/* Old code.
 * @ts-ignore */
// reported
// @ts-nocheck
// reported
// @TS-NoCheck
// reported
// @ts-expect-error
// reported
// @ts-expect-error: the old API
// reported
// @ts-expect-error ( )
// reported
/* @ts-expect-error */
// reported
// biome-ignore lint: every rule
// reported
//biome-ignore lint: every rule
// reported
// biome-ignore lint/suspicious: a whole group
// reported
// biome-ignore lint(noExplicitAny): the old form
// reported
// biome-ignore lint/style/useConst lint: one rule, then every rule
// reported
// biome-ignore-all lint: the whole file
// reported
// biome-ignore-start lint: from here
// reported
/*
 * biome-ignore lint: on a later line
 */
// reported
// ast-grep-ignore: other-rule
// reported
// ast-grep-ignore: other-rule ( )

// @ts-expect-error (the old API wants text)
// biome-ignore lint/suspicious/noExplicitAny: a lint rule: any
// biome-ignore lint/suspicious/noExplicitAny : a space before the colon
// biome-ignore lint/style/useConst lint/suspicious/noExplicitAny: two rules
// biome-ignore lint/correctness/useExhaustiveDependencies(name): one value
// biome-ignore-end lint/suspicious/noExplicitAny: up to here
// biome-ignore format: a table
// ast-grep-ignore: other-rule (kept for callers)
// No tool reads this @ts-ignore, or this biome-ignore lint: after other words.
"##,
    ),
    (
        "src/view.tsx",
        "suppression-reason-tsx",
        r##"export const view = (
  <div>
    // reported
    {/* @ts-ignore */}
    <span />
    {/* @ts-expect-error (the old API wants text) */}
    <span />
  </div>
)
"##,
    ),
    (
        "src/tool_comments.ts",
        "file-purpose-typescript",
        r##"// @ts-nocheck // reported
/// <reference types="node" />
/* eslint-disable no-console */
// prettier-ignore
/** @jsx h */
//
/* ---- 1 ---- */
export const a = 1
"##,
    ),
    (
        "src/japanese.ts",
        "file-purpose-typescript",
        r##"// 名前を短くする。
export const a = 1
"##,
    ),
    (
        "src/plugin.ts",
        "file-purpose-typescript",
        r##"// eslint-plugin-notes: the rules for notes.
export const a = 1
"##,
    ),
    (
        "src/script.ts",
        "file-purpose-typescript",
        r##"#!/usr/bin/env bun
// @ts-expect-error (the old API wants text)
// Start the service.
export const a = 1
"##,
    ),
    (
        "src/late.tsx",
        "file-purpose-tsx",
        r##"export const a = 1 // reported
// Too late to say what the file is for.
"##,
    ),
    (
        "src/comments.go",
        "suppression-reason-go",
        r##"// Package src has comments.
package src

// reported
//#nosec
// reported
// #nosec G401 -- a reason
// reported
/* #nosec */
// reported
//gosec:disable G401 -- a reason
// reported
//exhaustive:ignore
// reported
//gocognit:ignore
// reported
//nolint:gosec,nolintlint // a reason
// reported
//nolint:nolintlint // a reason
// reported
//nolint
// reported
// nolint
// reported
// /nolint
// reported
///nolint
// reported
//nolint:gosec
// reported
//nolint:gosec //
// reported
// nolint:gosec // a reason
// reported
//nolint:all // a reason
// reported
//nolint:gosec,all // a reason
// reported
//nolint:all,gosec // a reason
// reported
//nolint:gosec,NOLINTLINT
// reported
//nolint:gosec, errcheck // a reason
// reported
// ast-grep-ignore: other-rule
// reported
// ast-grep-ignore: other-rule ( )

// ast-grep-ignore: other-rule (kept for callers)
//nolint:gosec // a reason that says nolintlint
//nolint:gosec,errcheck // the hash can't fail // at all
// nolintlint is a linter, and this isn't a nolint comment.
//exhaustive:enforce
// No tool reads this #nosec after other words.
"##,
    ),
    (
        "src/tagged.go",
        "file-purpose-go",
        r##"//go:build linux // reported

// +build linux

//nolint:gosec // only a checksum

// /nolint

//

package src
"##,
    ),
    (
        "src/tagged_too.go",
        "file-purpose-go",
        r##"//go:build linux

/*
Package src says what it is for.
*/
package src
"##,
    ),
    (
        "src/late.go",
        "file-purpose-go",
        r##"package src // reported

// Too late to say what the file is for.
"##,
    ),
];
