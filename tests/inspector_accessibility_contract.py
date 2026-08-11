#!/usr/bin/env python3
"""Dependency-free accessibility contract for M2-009 Inspector views."""

from __future__ import annotations

from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VIEW_ROOT = ROOT / "ui" / "inspector" / "app"
VIEWS = ("entities", "claims", "beliefs")
CONTROLS = ("input", "select", "textarea")
REQUIRED_IDS = {
    "inspector-query-form",
    "api-base",
    "memory-capability",
    "resource-id",
    "world-at",
    "recorded-as-of",
    "load-inspector",
    "inspector-status",
    "inspector-results",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise SystemExit(message)


class InspectorHTML(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.elements: list[tuple[str, dict[str, str]]] = []
        self.ids: list[str] = []
        self.label_for: set[str] = set()
        self.implicit_labels: set[int] = set()
        self._open_labels = 0

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attributes = {name: value or "" for name, value in attrs}
        position = len(self.elements)
        self.elements.append((tag, attributes))
        if element_id := attributes.get("id"):
            self.ids.append(element_id)
        if tag == "label":
            self._open_labels += 1
            if target := attributes.get("for"):
                self.label_for.add(target)
        elif tag in CONTROLS and self._open_labels:
            self.implicit_labels.add(position)

    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        self.handle_starttag(tag, attrs)

    def handle_endtag(self, tag: str) -> None:
        if tag == "label":
            self._open_labels -= 1


def has_accessible_name(
    position: int,
    attributes: dict[str, str],
    document: InspectorHTML,
) -> bool:
    return bool(
        position in document.implicit_labels
        or attributes.get("id") in document.label_for
        or attributes.get("aria-label", "").strip()
        or attributes.get("aria-labelledby", "").strip()
    )


for view in VIEWS:
    path = VIEW_ROOT / view / "index.html"
    require(path.is_file(), f"{path.relative_to(ROOT)} is missing")

    document = InspectorHTML()
    document.feed(path.read_text(encoding="utf-8"))
    require(document._open_labels == 0, f"{view}: unclosed label element")
    require(len(document.ids) == len(set(document.ids)), f"{view}: duplicate element id")

    ids = set(document.ids)
    missing = sorted(REQUIRED_IDS - ids)
    require(not missing, f"{view}: missing required accessible controls: {missing}")

    html = next((attrs for tag, attrs in document.elements if tag == "html"), {})
    require(html.get("lang", "").strip(), f"{view}: html element needs a lang attribute")
    require(
        sum(tag == "main" for tag, _ in document.elements) == 1,
        f"{view}: document needs exactly one main landmark",
    )
    require(
        any(tag == "h1" for tag, _ in document.elements),
        f"{view}: document needs an h1",
    )

    navs = [attrs for tag, attrs in document.elements if tag == "nav"]
    require(navs, f"{view}: document needs navigation")
    require(
        all(attrs.get("aria-label") or attrs.get("aria-labelledby") for attrs in navs),
        f"{view}: every navigation landmark needs an accessible name",
    )
    require(
        any(tag == "a" and attrs.get("aria-current") == "page" for tag, attrs in document.elements),
        f"{view}: current navigation item must expose aria-current=page",
    )

    for position, (tag, attrs) in enumerate(document.elements):
        element_id = attrs.get("id", f"{tag} at position {position}")
        if tag in CONTROLS and attrs.get("type") != "hidden":
            require(
                has_accessible_name(position, attrs, document),
                f"{view}: {element_id} has no accessible name",
            )
        if tag == "button":
            require(
                attrs.get("type") in {"button", "submit", "reset"},
                f"{view}: {element_id} needs an explicit button type",
            )
        if "tabindex" in attrs:
            require(
                int(attrs["tabindex"]) <= 0,
                f"{view}: {element_id} uses a positive tabindex",
            )
        for reference_attribute in ("aria-labelledby", "aria-describedby"):
            for target in attrs.get(reference_attribute, "").split():
                require(
                    target in ids,
                    f"{view}: {element_id} references missing #{target}",
                )

    by_id = {attrs["id"]: (tag, attrs) for tag, attrs in document.elements if attrs.get("id")}
    capability_tag, capability = by_id["memory-capability"]
    require(
        capability_tag == "input" and capability.get("type") == "password",
        f"{view}: memory capability must be a password input",
    )
    require(
        capability.get("autocomplete") == "off",
        f"{view}: memory capability must disable autocomplete",
    )
    for exact_time in ("world-at", "recorded-as-of"):
        tag, attrs = by_id[exact_time]
        require(
            tag == "input" and attrs.get("type", "text") == "text",
            f"{view}: {exact_time} must preserve exact server time as text",
        )
        require(
            has_accessible_name(document.elements.index((tag, attrs)), attrs, document),
            f"{view}: {exact_time} needs an accessible label",
        )

    _, status = by_id["inspector-status"]
    require(status.get("role") == "status", f"{view}: status needs role=status")
    require(
        status.get("aria-live") == "polite",
        f"{view}: status needs aria-live=polite",
    )
    _, results = by_id["inspector-results"]
    require(
        results.get("aria-live") == "polite",
        f"{view}: results need aria-live=polite",
    )
    require(
        results.get("aria-busy") == "false",
        f"{view}: results need an explicit idle aria-busy state",
    )
    require(
        results.get("tabindex") == "-1",
        f"{view}: results need programmatic focus without changing tab order",
    )

print("M2-009 Inspector accessibility contract checks passed.")
