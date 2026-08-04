#!/usr/bin/env python3
"""Reject transaction control and psql commands in SQL migration sources."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path
import re
import sys


@dataclass(frozen=True)
class Token:
    value: str
    line: int


class SourcePolicyError(ValueError):
    def __init__(self, line: int, message: str) -> None:
        super().__init__(message)
        self.line = line


DOLLAR_QUOTE = re.compile(r"\$(?:[A-Za-z_][A-Za-z0-9_]*)?\$")


def _is_identifier_start(character: str) -> bool:
    return character == "_" or character.isalpha() or ord(character) >= 128


def _is_identifier_part(character: str) -> bool:
    return (
        character in {"_", "$"}
        or character.isalnum()
        or ord(character) >= 128
    )


def _transaction_diagnostic(tokens: list[Token]) -> SourcePolicyError | None:
    if not tokens:
        return None
    values = [token.value.upper() for token in tokens]
    first = values[0]
    forbidden_single = {
        "ABORT",
        "BEGIN",
        "COMMIT",
        "ROLLBACK",
        "SAVEPOINT",
    }
    if first in forbidden_single:
        return SourcePolicyError(
            tokens[0].line, "migration-owned transaction control is forbidden"
        )
    if first == "END" and (len(values) == 1 or values[1] in {"WORK", "TRANSACTION"}):
        return SourcePolicyError(
            tokens[0].line, "migration-owned transaction control is forbidden"
        )
    if (
        first in {"START", "PREPARE"}
        and len(values) >= 2
        and values[1] == "TRANSACTION"
    ):
        return SourcePolicyError(
            tokens[0].line, "migration-owned transaction control is forbidden"
        )
    if first == "RELEASE" and len(values) >= 2:
        return SourcePolicyError(
            tokens[0].line, "migration-owned transaction control is forbidden"
        )
    if first == "SET" and len(values) >= 2:
        transaction_index = 1
        if values[transaction_index] in {"LOCAL", "SESSION"}:
            transaction_index += 1
        if len(values) > transaction_index and values[transaction_index] == "TRANSACTION":
            return SourcePolicyError(
                tokens[0].line, "migration-owned transaction control is forbidden"
            )
    if (
        first == "SET"
        and len(values) >= 5
        and values[1:5] == ["SESSION", "CHARACTERISTICS", "AS", "TRANSACTION"]
    ):
        return SourcePolicyError(
            tokens[0].line, "migration-owned transaction control is forbidden"
        )
    return None


def validate_source(path: Path) -> None:
    source = path.read_text(encoding="utf-8")
    if "\ufeff" in source:
        bom_index = source.index("\ufeff")
        raise SourcePolicyError(
            source.count("\n", 0, bom_index) + 1,
            "UTF-8 byte-order marks are forbidden in migration sources",
        )
    length = len(source)
    index = 0
    line = 1
    statement: list[Token] = []

    while index < length:
        character = source[index]

        if character == "\n":
            line += 1
            index += 1
            continue
        if character.isspace():
            index += 1
            continue

        if source.startswith("--", index):
            newline = source.find("\n", index + 2)
            if newline == -1:
                index = length
            else:
                index = newline
            continue

        if source.startswith("/*", index):
            comment_line = line
            depth = 1
            index += 2
            while index < length and depth:
                if source.startswith("/*", index):
                    depth += 1
                    index += 2
                elif source.startswith("*/", index):
                    depth -= 1
                    index += 2
                else:
                    if source[index] == "\n":
                        line += 1
                    index += 1
            if depth:
                raise SourcePolicyError(comment_line, "unterminated block comment")
            continue

        if character == "\\":
            raise SourcePolicyError(
                line, "psql backslash commands are forbidden in migration sources"
            )

        dollar_match = DOLLAR_QUOTE.match(source, index)
        if dollar_match is not None:
            delimiter = dollar_match.group(0)
            quote_line = line
            content_start = dollar_match.end()
            closing = source.find(delimiter, content_start)
            if closing == -1:
                raise SourcePolicyError(quote_line, "unterminated dollar quote")
            line += source.count("\n", index, closing + len(delimiter))
            index = closing + len(delimiter)
            continue

        if character == "'":
            quote_line = line
            escape_string = False
            if index > 0 and source[index - 1] in {"e", "E"}:
                prefix = index - 1
                escape_string = prefix == 0 or not _is_identifier_part(source[prefix - 1])
            elif index >= 2 and source[index - 2 : index].lower() == "u&":
                prefix = index - 2
                escape_string = prefix == 0 or not _is_identifier_part(source[prefix - 1])
            index += 1
            while index < length:
                if source[index] == "\n":
                    line += 1
                    index += 1
                elif source[index] == "'":
                    if index + 1 < length and source[index + 1] == "'":
                        index += 2
                    else:
                        index += 1
                        break
                elif escape_string and source[index] == "\\":
                    index += min(2, length - index)
                else:
                    index += 1
            else:
                raise SourcePolicyError(quote_line, "unterminated single-quoted string")
            continue

        if character == '"':
            quote_line = line
            index += 1
            while index < length:
                if source[index] == "\n":
                    line += 1
                    index += 1
                elif source[index] == '"':
                    if index + 1 < length and source[index + 1] == '"':
                        index += 2
                    else:
                        index += 1
                        break
                else:
                    index += 1
            else:
                raise SourcePolicyError(quote_line, "unterminated quoted identifier")
            continue

        if character == ";":
            if error := _transaction_diagnostic(statement):
                raise error
            statement = []
            index += 1
            continue

        if _is_identifier_start(character):
            start = index
            token_line = line
            index += 1
            while index < length and _is_identifier_part(source[index]):
                index += 1
            statement.append(Token(source[start:index], token_line))
            continue

        index += 1

    if error := _transaction_diagnostic(statement):
        raise error


def migration_paths(directory: Path) -> list[Path]:
    if not directory.is_dir():
        raise FileNotFoundError(f"migration directory does not exist: {directory}")
    return sorted(directory.glob("*.sql"), key=lambda path: path.name)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("migrations_dir", type=Path)
    arguments = parser.parse_args()

    failures = 0
    try:
        paths = migration_paths(arguments.migrations_dir)
    except (OSError, UnicodeError) as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1

    for path in paths:
        try:
            validate_source(path)
        except (OSError, UnicodeError, SourcePolicyError) as error:
            line = error.line if isinstance(error, SourcePolicyError) else 1
            print(f"FAIL: {path}:{line}: {error}", file=sys.stderr)
            failures += 1

    if failures:
        return 1
    print("Migration source policy checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
