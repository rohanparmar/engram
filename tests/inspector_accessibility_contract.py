#!/usr/bin/env python3
"""Dependency-free accessibility contract for M2 Inspector views."""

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

identity_path = VIEW_ROOT / "identity" / "index.html"
require(identity_path.is_file(), f"{identity_path.relative_to(ROOT)} is missing")
identity = InspectorHTML()
identity.feed(identity_path.read_text(encoding="utf-8"))
require(identity._open_labels == 0, "identity: unclosed label element")
require(len(identity.ids) == len(set(identity.ids)), "identity: duplicate element id")
identity_ids = set(identity.ids)
identity_required = {
    "identity-query-form",
    "api-base",
    "identity-capability",
    "hypothesis-id",
    "load-identity",
    "identity-status",
    "identity-results",
    "identity-review-form",
    "resolution-id",
    "resolution-event-id",
    "identity-reason",
    "reverse-merge-form",
    "split-id",
    "compensation-event-id",
    "identity-receipt-results",
}
missing = sorted(identity_required - identity_ids)
require(not missing, f"identity: missing required accessible controls: {missing}")
require(
    sum(tag == "main" for tag, _ in identity.elements) == 1,
    "identity: document needs exactly one main landmark",
)
require(any(tag == "h1" for tag, _ in identity.elements), "identity: document needs an h1")
require(
    any(tag == "a" and attrs.get("aria-current") == "page" for tag, attrs in identity.elements),
    "identity: current navigation item must expose aria-current=page",
)
for position, (tag, attrs) in enumerate(identity.elements):
    element_id = attrs.get("id", f"{tag} at position {position}")
    if tag in CONTROLS and attrs.get("type") != "hidden":
        require(
            has_accessible_name(position, attrs, identity),
            f"identity: {element_id} has no accessible name",
        )
    if tag == "button":
        require(
            attrs.get("type") in {"button", "submit", "reset"},
            f"identity: {element_id} needs an explicit button type",
        )
    for reference_attribute in ("aria-labelledby", "aria-describedby"):
        for target in attrs.get(reference_attribute, "").split():
            require(target in identity_ids, f"identity: {element_id} references missing #{target}")

identity_by_id = {attrs["id"]: (tag, attrs) for tag, attrs in identity.elements if attrs.get("id")}
capability_tag, capability = identity_by_id["identity-capability"]
require(
    capability_tag == "input" and capability.get("type") == "password",
    "identity: capability must be a password input",
)
require(capability.get("autocomplete") == "off", "identity: capability must disable autocomplete")
_, identity_status = identity_by_id["identity-status"]
require(identity_status.get("role") == "status", "identity: status needs role=status")
require(identity_status.get("aria-live") == "polite", "identity: status needs aria-live=polite")
for results_id in ("identity-results", "identity-receipt-results"):
    _, results = identity_by_id[results_id]
    require(results.get("aria-live") == "polite", f"identity: {results_id} needs aria-live=polite")
    require(results.get("aria-busy") == "false", f"identity: {results_id} needs idle aria-busy")
    require(results.get("tabindex") == "-1", f"identity: {results_id} needs tabindex=-1")

print("M2-010 Identity Inspector accessibility contract checks passed.")

sync_path = VIEW_ROOT / "sync" / "index.html"
require(sync_path.is_file(), f"{sync_path.relative_to(ROOT)} is missing")
sync = InspectorHTML()
sync.feed(sync_path.read_text(encoding="utf-8"))
require(sync._open_labels == 0, "sync: unclosed label element")
require(len(sync.ids) == len(set(sync.ids)), "sync: duplicate element id")
sync_ids = set(sync.ids)
sync_required = {
    "sync-inspector-form",
    "api-base",
    "memory-capability",
    "sync-inspector-status",
    "sync-inspector-results",
}
missing = sorted(sync_required - sync_ids)
require(not missing, f"sync: missing required accessible controls: {missing}")
require(
    sum(tag == "main" for tag, _ in sync.elements) == 1,
    "sync: document needs exactly one main landmark",
)
require(any(tag == "h1" for tag, _ in sync.elements), "sync: document needs an h1")
require(
    any(tag == "a" and attrs.get("aria-current") == "page" for tag, attrs in sync.elements),
    "sync: current navigation item must expose aria-current=page",
)
for position, (tag, attrs) in enumerate(sync.elements):
    element_id = attrs.get("id", f"{tag} at position {position}")
    if tag in CONTROLS and attrs.get("type") != "hidden":
        require(
            has_accessible_name(position, attrs, sync),
            f"sync: {element_id} has no accessible name",
        )
    if tag == "button":
        require(
            attrs.get("type") in {"button", "submit", "reset"},
            f"sync: {element_id} needs an explicit button type",
        )
    if "tabindex" in attrs:
        require(int(attrs["tabindex"]) <= 0, f"sync: {element_id} uses a positive tabindex")
    for reference_attribute in ("aria-labelledby", "aria-describedby"):
        for target in attrs.get(reference_attribute, "").split():
            require(target in sync_ids, f"sync: {element_id} references missing #{target}")

sync_by_id = {attrs["id"]: (tag, attrs) for tag, attrs in sync.elements if attrs.get("id")}
capability_tag, capability = sync_by_id["memory-capability"]
require(
    capability_tag == "input" and capability.get("type") == "password",
    "sync: memory capability must be a password input",
)
require(capability.get("autocomplete") == "off", "sync: capability must disable autocomplete")
_, sync_status = sync_by_id["sync-inspector-status"]
require(sync_status.get("role") == "status", "sync: status needs role=status")
require(sync_status.get("aria-live") == "polite", "sync: status needs aria-live=polite")
_, sync_results = sync_by_id["sync-inspector-results"]
require(sync_results.get("aria-live") == "polite", "sync: results needs aria-live=polite")
require(sync_results.get("aria-busy") == "false", "sync: results needs idle aria-busy")
require(sync_results.get("tabindex") == "-1", "sync: results needs tabindex=-1")

sync_app = (VIEW_ROOT / "sync" / "app.js").read_text(encoding="utf-8")
require(
    'class="event-error-action" type="button"' in sync_app,
    "sync: Event failure action needs an explicit button type",
)
require(
    'aria-controls="${target}"' in sync_app,
    "sync: Event failure action must target its per-boot panel",
)
require(
    'aria-label="Explain Event failures for robot ${robotId} boot ${boot.robot_boot_id}"'
    in sync_app,
    "sync: Event failure action must name both robot and boot",
)
require(
    'class="sync-error-results"' in sync_app
    and 'aria-label="Event failure explanation for robot ${robotId} boot ${boot.robot_boot_id}"'
    in sync_app,
    "sync: lazy Event failure panel must name both robot and boot",
)
require(
    'class="sync-error-results" role="region"' in sync_app,
    "sync: lazy Event failure panel must expose a named region",
)
require(
    'class="sync-error-panel" aria-labelledby="sync-error-title-' in sync_app,
    "sync: loaded Event failure panel needs a labelled region",
)

print("M3-011A Sync Inspector accessibility contract checks passed.")
print("M3-011B Sync Event failure accessibility contract checks passed.")

robots_path = VIEW_ROOT / "robots" / "index.html"
require(robots_path.is_file(), f"{robots_path.relative_to(ROOT)} is missing")
robots = InspectorHTML()
robots.feed(robots_path.read_text(encoding="utf-8"))
require(robots._open_labels == 0, "robots: unclosed label element")
require(len(robots.ids) == len(set(robots.ids)), "robots: duplicate element id")
robot_ids = set(robots.ids)
robot_required = {
    "robot-registry-form",
    "api-base",
    "memory-capability",
    "robot-registry-status",
    "robot-registry-results",
    "robot-history-results",
}
missing = sorted(robot_required - robot_ids)
require(not missing, f"robots: missing required accessible controls: {missing}")
require(
    sum(tag == "main" for tag, _ in robots.elements) == 1,
    "robots: document needs exactly one main landmark",
)
require(any(tag == "h1" for tag, _ in robots.elements), "robots: document needs an h1")
require(
    any(tag == "a" and attrs.get("aria-current") == "page" for tag, attrs in robots.elements),
    "robots: current navigation item must expose aria-current=page",
)
for position, (tag, attrs) in enumerate(robots.elements):
    element_id = attrs.get("id", f"{tag} at position {position}")
    if tag in CONTROLS and attrs.get("type") != "hidden":
        require(
            has_accessible_name(position, attrs, robots),
            f"robots: {element_id} has no accessible name",
        )
    if tag == "button":
        require(
            attrs.get("type") in {"button", "submit", "reset"},
            f"robots: {element_id} needs an explicit button type",
        )
    if "tabindex" in attrs:
        require(int(attrs["tabindex"]) <= 0, f"robots: {element_id} uses a positive tabindex")
    for reference_attribute in ("aria-labelledby", "aria-describedby", "aria-controls"):
        for target in attrs.get(reference_attribute, "").split():
            require(target in robot_ids, f"robots: {element_id} references missing #{target}")

robots_by_id = {attrs["id"]: (tag, attrs) for tag, attrs in robots.elements if attrs.get("id")}
capability_tag, capability = robots_by_id["memory-capability"]
require(
    capability_tag == "input" and capability.get("type") == "password",
    "robots: memory capability must be a password input",
)
require(capability.get("autocomplete") == "off", "robots: capability must disable autocomplete")
_, robot_status = robots_by_id["robot-registry-status"]
require(robot_status.get("role") == "status", "robots: status needs role=status")
require(robot_status.get("aria-live") == "polite", "robots: status needs aria-live=polite")
for results_id in ("robot-registry-results", "robot-history-results"):
    _, results = robots_by_id[results_id]
    require(results.get("aria-live") == "polite", f"robots: {results_id} needs aria-live=polite")
    require(results.get("aria-busy") == "false", f"robots: {results_id} needs idle aria-busy")
    require(results.get("tabindex") == "-1", f"robots: {results_id} needs tabindex=-1")

robot_app = (VIEW_ROOT / "robots" / "app.js").read_text(encoding="utf-8")
require(
    'class="history-action" type="button"' in robot_app,
    "robots: dynamic history action needs an explicit button type",
)
require(
    'aria-controls="robot-history-results"' in robot_app,
    "robots: dynamic history action must target the shared history region",
)
require(
    'aria-label="Load retained history for robot ${escapeHtml(robot.robot_id)}"' in robot_app,
    "robots: each dynamic history action must name its target robot",
)
require(
    '<details class="manifest-version"' in robot_app and "<summary>" in robot_app,
    "robots: retained versions need native keyboard-operable disclosure controls",
)
require(
    'class="manifest-history" tabindex="-1"' in robot_app,
    "robots: loaded history needs programmatic focus",
)

print("M3-007B Robot history accessibility contract checks passed.")

for proposal_view in ("models", "proposals"):
    proposal_path = VIEW_ROOT / proposal_view / "index.html"
    require(proposal_path.is_file(), f"{proposal_path.relative_to(ROOT)} is missing")
    proposal = InspectorHTML()
    proposal.feed(proposal_path.read_text(encoding="utf-8"))
    require(proposal._open_labels == 0, f"{proposal_view}: unclosed label element")
    require(
        len(proposal.ids) == len(set(proposal.ids)),
        f"{proposal_view}: duplicate element id",
    )
    proposal_ids = set(proposal.ids)
    required = {
        "model-proposal-form",
        "api-base",
        "memory-capability",
        "model-event-id",
        "model-proposal-status",
        "model-proposal-results",
    }
    missing = sorted(required - proposal_ids)
    require(
        not missing,
        f"{proposal_view}: missing required accessible controls: {missing}",
    )
    require(
        sum(tag == "main" for tag, _ in proposal.elements) == 1,
        f"{proposal_view}: document needs exactly one main landmark",
    )
    require(
        any(tag == "h1" for tag, _ in proposal.elements),
        f"{proposal_view}: document needs an h1",
    )
    require(
        any(tag == "a" and attrs.get("aria-current") == "page" for tag, attrs in proposal.elements),
        f"{proposal_view}: current navigation item must expose aria-current=page",
    )
    for position, (tag, attrs) in enumerate(proposal.elements):
        element_id = attrs.get("id", f"{tag} at position {position}")
        if tag in CONTROLS and attrs.get("type") != "hidden":
            require(
                has_accessible_name(position, attrs, proposal),
                f"{proposal_view}: {element_id} has no accessible name",
            )
        if tag == "button":
            require(
                attrs.get("type") in {"button", "submit", "reset"},
                f"{proposal_view}: {element_id} needs an explicit button type",
            )
        if "tabindex" in attrs:
            require(
                int(attrs["tabindex"]) <= 0,
                f"{proposal_view}: {element_id} uses a positive tabindex",
            )
    by_id = {attrs["id"]: (tag, attrs) for tag, attrs in proposal.elements if attrs.get("id")}
    capability_tag, capability = by_id["memory-capability"]
    require(
        capability_tag == "input" and capability.get("type") == "password",
        f"{proposal_view}: memory capability must be a password input",
    )
    require(
        capability.get("autocomplete") == "off",
        f"{proposal_view}: memory capability must disable autocomplete",
    )
    _, status = by_id["model-proposal-status"]
    require(status.get("role") == "status", f"{proposal_view}: status needs role=status")
    require(
        status.get("aria-live") == "polite",
        f"{proposal_view}: status needs aria-live=polite",
    )
    _, results = by_id["model-proposal-results"]
    require(
        results.get("aria-live") == "polite",
        f"{proposal_view}: results need aria-live=polite",
    )
    require(
        results.get("aria-busy") == "false",
        f"{proposal_view}: results need idle aria-busy",
    )
    require(
        results.get("tabindex") == "-1",
        f"{proposal_view}: results need tabindex=-1",
    )

print("M4-008 Model proposal Inspector accessibility checks passed.")
