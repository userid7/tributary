"""Keep this repo's own Tributary space in step with git (we run Tributary's development in Tributary).

Usage:
  python scripts/dogfood_sync.py docs      # mirror the docs into pages (create or update; unchanged pages are left alone)
  python scripts/dogfood_sync.py tickets   # one-off: .scratch tickets into tickets (safe to rerun)

Auth: TRIB_TOKEN (an API key, sent as Bearer) or TRIB_USERNAME and TRIB_PASSWORD (a login).
TRIB_URL defaults to http://127.0.0.1:8080, TRIB_SPACE to tributary.

Git stays the source of truth for the docs: every page starts with a note saying so, and this script overwrites
the page with the file. Relative links between mirrored docs become page links.
"""
import json, os, posixpath, re, subprocess, sys, urllib.error, urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
URL = os.environ.get("TRIB_URL", "http://127.0.0.1:8080").rstrip("/")
SPACE = os.environ.get("TRIB_SPACE", "tributary")
HEADERS = {"Content-Type": "application/json"}

# (repo path, page title, parent title or None). Folder pages have no file.
DOCS = [
    (None, "Docs", None),
    ("CLAUDE.md", "CLAUDE", "Docs"),
    ("docs/SPEC.md", "SPEC", "Docs"),
    ("DESIGN.md", "DESIGN", "Docs"),
    ("docs/ARCHITECTURE.md", "ARCHITECTURE", "Docs"),
    ("docs/FRONTEND.md", "FRONTEND", "Docs"),
    ("docs/MCP.md", "MCP", "Docs"),
    ("GLOSSARY.md", "GLOSSARY", "Docs"),
    ("SKILL.md", "SKILL", "Docs"),
    (None, "Agents", "Docs"),
    (None, "Research", "Docs"),
]
for folder, parent in (("docs/agents", "Agents"), ("docs/research", "Research")):
    for f in sorted((ROOT / folder).glob("*.md")):
        DOCS.append((f"{folder}/{f.name}", f.stem, parent))
DOCS = [d for d in DOCS if d[0] is None or (ROOT / d[0]).exists()]


def call(method, path, body=None):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(URL + path, data=data, method=method, headers=HEADERS)
    try:
        with urllib.request.urlopen(req) as r:
            raw = r.read()
            if "trib_session=" in (r.headers.get("Set-Cookie") or ""):
                HEADERS["Cookie"] = r.headers["Set-Cookie"].split(";")[0]
            return json.loads(raw) if raw else None
    except urllib.error.HTTPError as e:
        sys.exit(f"{method} {path}: {e.code} {e.read().decode(errors='replace')[:300]}")


def login():
    if os.environ.get("TRIB_TOKEN"):
        HEADERS["Authorization"] = "Bearer " + os.environ["TRIB_TOKEN"]
    elif os.environ.get("TRIB_USERNAME"):
        call("POST", "/api/login", {"username": os.environ["TRIB_USERNAME"], "password": os.environ["TRIB_PASSWORD"]})
    else:
        sys.exit("Set TRIB_TOKEN, or TRIB_USERNAME and TRIB_PASSWORD.")


def sha():
    return subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()


def sync_docs():
    pages = call("GET", f"/api/spaces/{SPACE}/tree")["pages"]
    ids = {(p["parent_id"], p["title"]): p["id"] for p in pages}
    by_path = {}
    # Pass 1: every page exists (so links can point at it).
    for path, title, parent in DOCS:
        pid = None if parent is None else by_path[parent]
        key = (pid, title)
        if key not in ids:
            ids[key] = call("POST", f"/api/spaces/{SPACE}/pages", {"title": title, "parent_id": pid, "markdown": ""})["page"]["id"]
            print("created", title)
        by_path[title] = ids[key]
        if path:
            by_path[path] = ids[key]
    # Pass 2: text.
    rev, changed = sha(), 0
    for path, title, parent in DOCS:
        page = call("GET", f"/api/spaces/{SPACE}/pages/{by_path[title]}")["page"]
        want = render(path, title, by_path)
        if page["markdown"].strip() != want.strip():
            call("PUT", f"/api/spaces/{SPACE}/pages/{page['id']}",
                 {"markdown": want, "base_version": page["version"], "summary": f"Synced from git {rev}"})
            changed += 1
            print("updated", title)
    print(f"docs: {changed} page(s) updated, {len(DOCS) - changed} unchanged")


def render(path, title, by_path):
    if path is None:
        kids = [(p, t) for p, t, par in DOCS if par == title]
        lines = [f"- [{t}](/s/{SPACE}/p/{by_path[t]})" for p, t in kids]
        note = "> These pages mirror the docs in git. Edit the files in git, not here; `python scripts/dogfood_sync.py docs` refreshes them.\n\n" if title == "Docs" else ""
        return note + "\n".join(lines) + "\n"
    text = (ROOT / path).read_text(encoding="utf-8")
    here = posixpath.dirname(path)

    def link(m):
        target, anchor = m.group(2), m.group(3) or ""
        resolved = posixpath.normpath(posixpath.join(here, target))
        pid = by_path.get(resolved)
        return f"]({'/s/' + SPACE + '/p/' + str(pid) if pid else target}{anchor})" if pid else m.group(0)

    text = re.sub(r"\]\((?!https?:|/)(([^)#\s]+\.md))(#[^)\s]*)?\)", link, text)
    return f"> Mirror of `{path}` in git. Edit the file in git, not here.\n\n{text}"


# ---- tickets ----------------------------------------------------------------------------------

DONE = {"done", "resolved", "wontfix"}


def sync_tickets():
    settings = call("GET", f"/api/spaces/{SPACE}/tickets/settings")
    if not settings["enabled"]:
        call("PUT", f"/api/spaces/{SPACE}/tickets/settings", {"enabled": True, "prefix": "TRIB"})
    statuses = call("GET", f"/api/spaces/{SPACE}/ticket-statuses")["statuses"]
    todo = next(s["id"] for s in statuses if s["category"] == "todo")
    doing = next(s["id"] for s in statuses if s["category"] == "in_progress")
    done = next(s["id"] for s in statuses if s["category"] == "done")
    status_of = lambda state: done if state in DONE else doing if state == "in-progress" else todo
    fields = call("GET", f"/api/spaces/{SPACE}/ticket-fields")["fields"]
    source = next((f["id"] for f in fields if f["name"] == "Source"), None)
    if source is None:
        source = call("POST", f"/api/spaces/{SPACE}/ticket-fields", {"name": "Source", "kind": "text"})["field"]["id"]
    seen = {}  # Source path -> key, so a rerun skips what is already in
    cursor = None
    while True:
        q = f"/api/spaces/{SPACE}/tickets?limit=200" + (f"&cursor={cursor}" if cursor else "")
        res = call("GET", q)
        for t in res["tickets"]:
            for f in t.get("fields", []):
                if f["id"] == source:
                    seen[f["value"]] = t["key"]
        cursor = res.get("next_cursor")
        if not cursor:
            break
    made = 0
    for feature in sorted((ROOT / ".scratch").iterdir()):
        issues = sorted((feature / "issues").glob("*.md")) if (feature / "issues").is_dir() else []
        if not issues:
            continue
        rel = f".scratch/{feature.name}"
        parsed = [parse(f) for f in issues]
        all_done = all(p["state"] in DONE for p in parsed)
        if rel not in seen:
            spec = feature / "spec.md"
            body = spec.read_text(encoding="utf-8") if spec.exists() else ""
            m = re.match(r"(m\d+)-(.*)", feature.name)
            name = f"{m.group(1).upper()} {m.group(2).replace('-', ' ').capitalize()}" if m else feature.name
            t = call("POST", f"/api/spaces/{SPACE}/tickets", {
                "title": name, "type": "epic", "markdown": body,
                "status_id": done if all_done else todo, "fields": {str(source): rel}})
            seen[rel] = t["ticket"]["key"] if "ticket" in t else t["key"]
            made += 1
            print("epic", seen[rel], name)
        epic = seen[rel]
        for f, p in zip(issues, parsed):
            path = f"{rel}/issues/{f.name}"
            if path in seen:
                continue
            # The triage word (ready-for-human, wontfix, ...) and the ticket's Type become labels.
            labels = [l for l in (None if p["state"] in ("done", "resolved", "in-progress") else p["state"], p["type"]) if l]
            t = call("POST", f"/api/spaces/{SPACE}/tickets", {
                "title": p["title"], "type": "task", "markdown": p["body"], "epic": epic,
                "status_id": status_of(p["state"]), "labels": labels,
                "fields": {str(source): path}})
            seen[path] = t["ticket"]["key"] if "ticket" in t else t["key"]
            made += 1
            print("ticket", seen[path], p["title"])
    print(f"tickets: {made} created, {len(seen) - made} already there")


def parse(f):
    text = f.read_text(encoding="utf-8").replace("\r\n", "\n")
    lines = text.split("\n")
    title = f.stem
    if lines and lines[0].startswith("# "):
        title = re.sub(r"^\d+:\s*", "", lines[0][2:]).strip()
        lines = lines[1:]
    state = ttype = None
    keep = []
    for i, line in enumerate(lines):
        m = re.match(r"^(Status|Type):\s*([a-z-]+)(.*)$", line.strip(), re.I)
        if m and i < 12:
            word, rest = m.group(2).lower(), m.group(3).strip(" ,")
            if m.group(1).lower() == "status" and state is None:
                state = word
            elif m.group(1).lower() == "type" and ttype is None:
                ttype = word
            if not rest:  # a bare value is now a field or label; a line with notes stays in the text
                continue
        keep.append(line)
    return {"title": title[:200], "state": state or "needs-triage", "type": ttype, "body": "\n".join(keep).strip() + "\n"}


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what not in ("docs", "tickets"):
        sys.exit(__doc__)
    login()
    sync_docs() if what == "docs" else sync_tickets()
