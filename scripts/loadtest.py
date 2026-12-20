"""Tributary load test: seed many pages and users, then hit the server with concurrent users.

Usage: python scripts/loadtest.py <trib binary> <empty data dir> [pages_per_space=2500] [levels=10,30,60] [seconds=30] [--check] [--allow NAME] [--threads] [--tickets N]
The data dir is deleted and recreated. Each simulated user sends requests back to back with no pause:
65% page views, 10% tree, 12% search, 5% recent changes, 8% edit and save. RSS comes from PowerShell on Windows and /proc on Linux.

Realistic corpus (optional): set LOADTEST_CORPUS to a JSON lines file of {space, title, markdown} made by the
search benchmark (`TRIB_BENCH_EXPORT=corpus.jsonl cargo test export_corpus`). Its spaces and pages replace the
generated ones (pages_per_space is ignored) and the search step uses the benchmark's queries from corpus.jsonl.queries.json.

Budget gate: `--check` needs the 10,000-page corpus (`TRIB_BENCH_EXPORT=corpus.jsonl TRIB_BENCH_PAGES=10000 cargo test --release export_corpus`),
runs levels 10 and 60 and exits 1 when a SPEC section 2 budget is missed (p95 at 10 users: page view 50, tree 50, search 100, save 150 ms;
quick switcher 20 ms), when any request errors, or when peak RSS at 60 users reaches 100 MB.
`--allow search` skips a named budget (view, tree, search, save, switcher). Simulated users are processes, because Python threads share one GIL
and can cap the request rate; `--threads` switches back to threads to compare.

Tickets phase: `--tickets N` (default 0, off) turns tickets on in space "eng" through the API, creates N tickets (spread over the default
statuses, about half with points, about 1 in 7 in one active sprint, about 1 in 3 under one of 20 epics), then at 10 simulated users measures
the list request (GET /api/spaces/eng/tickets?limit=50) and the board load (the active-sprint pages of 200 the board reads, one after the other;
printed as the whole load and as each page request). `LOADTEST_TICKET_USERS` changes the 10 (to compare one user with ten). With `--check` too, a p95 over 50 ms (SPEC section 2 page-view budget, one request) for the list
or for a board page request fails the run; the whole board load (4 requests for the generated sprint) is printed for reference. Needs the space "eng" (the default spaces have it).
"""
import argparse, http.client, json, multiprocessing, os, random, shutil, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
from urllib.parse import quote

ap = argparse.ArgumentParser()
ap.add_argument("bin")
ap.add_argument("data")
ap.add_argument("pages", nargs="?", type=int, default=2500)
ap.add_argument("levels", nargs="?", default="10,30,60")
ap.add_argument("seconds", nargs="?", type=int, default=30)
ap.add_argument("--check", action="store_true")
ap.add_argument("--allow", action="append", default=[], choices=["view", "tree", "search", "save", "switcher", "tickets-list", "tickets-board"])
ap.add_argument("--threads", action="store_true")
ap.add_argument("--tickets", type=int, default=0)
ARGS = ap.parse_args()
BIN, DATA, PER_SPACE, SECS = ARGS.bin, ARGS.data, ARGS.pages, ARGS.seconds
LEVELS = [10, 60] if ARGS.check else [int(x) for x in ARGS.levels.split(",")]
PORT = 8092
HOST = "127.0.0.1"
ORIGIN = f"http://{HOST}:{PORT}"
SPACES = ["eng", "ops", "sales", "hr"]
CORPUS = {}  # space -> [(title, markdown)] when LOADTEST_CORPUS is set
QUERIES = []
if os.environ.get("LOADTEST_CORPUS"):
    with open(os.environ["LOADTEST_CORPUS"], encoding="utf-8") as f:
        for line in f:
            row = json.loads(line)
            CORPUS.setdefault(row["space"], []).append((row["title"], row["markdown"]))
    SPACES = list(CORPUS)
    with open(os.environ["LOADTEST_CORPUS"] + ".queries.json", encoding="utf-8") as f:
        QUERIES = json.load(f)
N_USERS = 30
PW = "measure-password-123"
WORDS = "deploy cluster backup incident runbook onboarding invoice policy release schema migration latency budget roadmap review".split()


class Client:
    def __init__(self):
        self.c = http.client.HTTPConnection(HOST, PORT, timeout=30)
        self.cookie = ""

    def req(self, method, path, body=None, parse=True):
        h = {"Origin": ORIGIN}
        if self.cookie:
            h["Cookie"] = self.cookie
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            h["Content-Type"] = "application/json"
        for attempt in (0, 1):
            try:
                self.c.request(method, path, data, h)
                r = self.c.getresponse()
                raw = r.read()
                break
            except (http.client.HTTPException, OSError):
                self.c.close()
                self.c = http.client.HTTPConnection(HOST, PORT, timeout=30)
                if attempt:
                    raise
        for k, v in r.getheaders():
            if k.lower() == "set-cookie":
                self.cookie = v.split(";", 1)[0]
        try:
            js = json.loads(raw) if raw and parse else None
        except ValueError:
            js = None
        return r.status, js

    def login(self, user, pw):
        s, js = self.req("POST", "/api/login", {"username": user, "password": pw})
        assert s == 200, (user, s, js)


def page_md(i):
    rnd = random.Random(i)
    parts = [f"# Page {i}\n"]
    for sec in range(rnd.randint(4, 12)):
        words = " ".join(rnd.choice(WORDS) for _ in range(60))
        parts.append(f"## Section {sec}\n\n{words}. See [[Page {rnd.randint(0, PER_SPACE - 1)}]].\n\n- item `{rnd.choice(WORDS)}`\n- **{rnd.choice(WORDS)}**")
    return "\n\n".join(parts)


def rss(pid):
    """(current, peak) resident MB of the server."""
    if sys.platform.startswith("linux"):
        kb = {}
        for line in open(f"/proc/{pid}/status"):
            if line.startswith(("VmRSS:", "VmHWM:")):
                kb[line.split(":")[0]] = int(line.split()[1]) / 1024
        return kb["VmRSS"], kb["VmHWM"]
    out = subprocess.run(["powershell", "-NoProfile", "-Command",
                          f"$p=Get-Process -Id {pid}; '{{0:N1}} {{1:N1}}' -f ($p.WorkingSet64/1MB), ($p.PeakWorkingSet64/1MB)"],
                         capture_output=True, text=True).stdout.split()
    return float(out[0].replace(",", "")), float(out[1].replace(",", ""))


def worker(arg):
    n, users, ids = arg
    stats, errors, saves = {}, {}, {}
    name = users[n % N_USERS]
    c = Client()
    c.login(name, PW)
    stop = time.time() + SECS  # after login, so slow logins do not eat the window
    rnd = random.Random(n)
    mine = [k for k in SPACES if (n % N_USERS + SPACES.index(k)) % 4 != 3]
    while time.time() < stop:
        k = rnd.choice(mine)
        pid_ = rnd.choice(ids[k])
        r = rnd.random()
        if r < 0.05:
            # The quick switcher sends a few letters of a title while typing.
            w = (rnd.choice(QUERIES) if QUERIES else rnd.choice(WORDS)).split()[0]
            op, calls = "switcher", [("GET", f"/api/switch?q={quote(w[:rnd.randint(2, max(2, len(w)))])}", None)]
        elif r < 0.65:
            op, calls = "view page", [("GET", f"/api/spaces/{k}/pages/{pid_}", None)]
        elif r < 0.75:
            op, calls = "tree", [("GET", f"/api/spaces/{k}/tree", None)]
        elif r < 0.87:
            q = quote(rnd.choice(QUERIES)) if QUERIES else f"{rnd.choice(WORDS)}+{rnd.choice(WORDS)}"
            op, calls = "search", [("GET", f"/api/search?q={q}", None)]
        elif r < 0.92:
            op, calls = "recent", [("GET", "/api/recent", None)]
        else:
            op, calls = "edit+save", None
        t = time.perf_counter()
        if calls:
            s, _ = c.req(*calls[0], parse=False)  # parsing a big body would time the client, not the server
            ok = s == 200
        else:
            s, js = c.req("GET", f"/api/spaces/{k}/pages/{pid_}")
            ok = s == 200
            if ok:
                v = js.get("version") or js.get("page", {}).get("version")
                md = js.get("markdown") or js.get("page", {}).get("markdown", "")
                s, _ = c.req("PUT", f"/api/spaces/{k}/pages/{pid_}",
                             {"markdown": md + f"\n\nEdit by {name} at {time.time()}", "base_version": v})
                # 403 for viewers and 409 for a conflicting save are expected answers, not failures.
                ok = s in (200, 403, 409)
                saves[s] = saves.get(s, 0) + 1
        dt = time.perf_counter() - t
        stats.setdefault(op, []).append(dt)
        if not ok:
            errors[(op, s)] = errors.get((op, s), 0) + 1
    return stats, errors, saves


def ticket_worker(n):
    """One simulated user of the tickets phase: the list, then the board, back to back."""
    stats, errors = {}, {}
    c = Client()
    c.login("admin", PW)
    stop = time.time() + SECS
    while time.time() < stop:
        # A reference for the machine: a cached page tree is one cheap read (the floor of a request here), and a list of one row is the fixed cost of the list.
        t = time.perf_counter()
        c.req("GET", "/api/spaces/eng/tree", parse=False)
        stats.setdefault("reference: tree", []).append(time.perf_counter() - t)
        t = time.perf_counter()
        c.req("GET", "/api/spaces/eng/tickets?limit=1", parse=False)
        stats.setdefault("reference: 1 row", []).append(time.perf_counter() - t)
        t = time.perf_counter()
        s, _ = c.req("GET", "/api/spaces/eng/tickets?limit=50", parse=False)
        stats.setdefault("ticket list", []).append(time.perf_counter() - t)
        if s != 200:
            errors[("ticket list", s)] = errors.get(("ticket list", s), 0) + 1
        # The board reads the active sprint in pages of 200 until the cursor ends (web/src/app/board.js).
        t = time.perf_counter()
        cursor, s = "", 200
        while True:
            t1 = time.perf_counter()
            s, js = c.req("GET", "/api/spaces/eng/tickets?sprint=active&limit=200" + (f"&cursor={quote(cursor)}" if cursor else ""))
            stats.setdefault("board page", []).append(time.perf_counter() - t1)
            cursor = (js or {}).get("next_cursor")
            if s != 200 or not cursor:
                break
        stats.setdefault("board load", []).append(time.perf_counter() - t)
        if s != 200:
            errors[("board load", s)] = errors.get(("board load", s), 0) + 1
    return stats, errors


def tickets_phase(pid):
    """Turns tickets on in "eng", creates ARGS.tickets of them, then times the list and the board at 10 users."""
    admin = Client()
    admin.login("admin", PW)
    s, js = admin.req("PUT", "/api/spaces/eng/tickets/settings", {"enabled": True})
    assert s == 200, (s, js)
    prefix = js.get("prefix") or "ENG"
    s, js = admin.req("GET", "/api/spaces/eng/ticket-statuses")
    statuses = [x["id"] for x in js["statuses"]]
    today = time.time() // 86400
    day = lambda d: time.strftime("%Y-%m-%d", time.gmtime((today + d) * 86400))
    s, js = admin.req("POST", "/api/spaces/eng/sprints", {"name": "Sprint 1", "starts_on": day(0), "ends_on": day(13)})
    assert s == 201, (s, js)
    sprint = js["sprint"]["id"]
    s, js = admin.req("POST", f"/api/spaces/eng/sprints/{sprint}/start", {})
    assert s == 200, (s, js)
    epics = 20
    for i in range(epics):
        s, js = admin.req("POST", "/api/spaces/eng/tickets", {"title": f"Epic {i}", "type": "epic"})
        assert s == 201, (s, js)
    n = max(ARGS.tickets - epics, 0)
    kinds = ["task", "story", "bug"]
    t0 = time.time()

    def make(part):
        c = Client()
        c.login("admin", PW)
        for i in range(part, n, 4):
            body = {"title": f"Ticket {i} {WORDS[i % len(WORDS)]}", "type": kinds[i % 3], "status_id": statuses[i % len(statuses)]}
            if i % 2:
                body["points"] = [1, 2, 3, 5, 8][i % 5]
            if i % 7 == 0:
                body["sprint_id"] = sprint
            if i % 3 == 0:
                body["epic"] = f"{prefix}-{1 + i % epics}"
            s, js = c.req("POST", "/api/spaces/eng/tickets", body, parse=False)
            assert s == 201, (s, js)

    with ThreadPoolExecutor(4) as ex:
        list(ex.map(make, range(4)))
    print(f"\nseeded {epics + n} tickets in {time.time() - t0:.0f}s; sprint holds about {n // 7}", flush=True)
    users = int(os.environ.get("LOADTEST_TICKET_USERS", 10))
    with multiprocessing.Pool(users) as pool:
        results = pool.map(ticket_worker, range(users), chunksize=1)
    stats, errors = {}, {}
    for st, er in results:
        for op, xs in st.items():
            stats.setdefault(op, []).extend(xs)
        for k, v in er.items():
            errors[k] = errors.get(k, 0) + v
    TICKET_STATS[0] = stats
    TICKET_STATS.append(errors)
    print(f"== tickets phase, {users} users, {SECS}s: errors {errors or 'none'}, peak RSS {rss(pid)[1]:.1f} MB")
    for op, xs in sorted(stats.items()):
        print(f"  {op:15s} n={len(xs):6d}  p50 {pct(xs, .5):6.1f} ms  p95 {pct(xs, .95):6.1f} ms  p99 {pct(xs, .99):6.1f} ms  max {max(xs) * 1000:7.1f} ms")
    return errors


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(len(xs) * p))] * 1000 if xs else 0


def main():
    if ARGS.check and sum(len(v) for v in CORPUS.values()) < 10000:
        sys.exit("--check needs LOADTEST_CORPUS with 10,000 pages (see the usage note at the top)")
    if ARGS.tickets and "eng" not in SPACES:
        sys.exit('--tickets needs the space "eng"')
    shutil.rmtree(DATA, ignore_errors=True)
    os.makedirs(DATA)
    env = dict(os.environ, TRIB_DATA_DIR=DATA, TRIB_BIND=f"{HOST}:{PORT}", TRIB_BASE_URL=ORIGIN)
    subprocess.run([BIN, "user", "create", "--site-admin", "admin"], input=PW + "\n", text=True, env=env, check=True, capture_output=True)
    log = open(os.path.join(DATA, "serve.log"), "w")
    srv = subprocess.Popen([BIN, "serve"], env=env, stdout=log, stderr=log)
    try:
        for _ in range(100):
            try:
                if Client().req("GET", "/api/health")[0] == 200:
                    break
            except OSError:
                time.sleep(0.1)
        results = run(srv.pid)
    finally:
        srv.terminate()
        srv.wait()
    if ARGS.check:
        sys.exit(check(results))


BUDGETS = [("view", "view page", 50), ("tree", "tree", 50), ("search", "search", 100), ("save", "edit+save", 150), ("switcher", "switcher", 20)]


TICKET_BUDGETS = [("tickets-list", "ticket list"), ("tickets-board", "board page")]
TICKET_STATS = [{}]  # the tickets phase's timings by op, filled by tickets_phase


def check(results):
    """Prints the PASS/FAIL table; returns the exit code."""
    stats, _, _ = results[10]
    bad = []
    print("\nBudget check (10 users, p95):")
    for name, op, limit in BUDGETS:
        v = pct(stats[op], .95)
        status = "SKIP" if name in ARGS.allow else ("PASS" if v <= limit else "FAIL")
        bad += [name] if status == "FAIL" else []
        print(f"  {status}  {op:10s} p95 {v:6.1f} ms  budget {limit} ms")
    for name, op in TICKET_BUDGETS:
        v = TICKET_STATS[0].get(op)
        if v is None:
            continue
        v = pct(v, .95)
        status = "SKIP" if name in ARGS.allow else ("PASS" if v <= 50 else "FAIL")
        bad += [name] if status == "FAIL" else []
        print(f"  {status}  {op:10s} p95 {v:6.1f} ms  budget 50 ms")
    if len(TICKET_STATS) > 1 and TICKET_STATS[1]:
        bad += ["errors"]
        print(f"  FAIL  errors in the tickets phase: {TICKET_STATS[1]}")
    for level, (_, errors, peak) in results.items():
        status = "FAIL" if errors else "PASS"
        bad += ["errors"] if errors else []
        print(f"  {status}  errors at {level} users: {errors or 'none'}")
    peak = results[60][2]
    status = "PASS" if peak < 100 else "FAIL"
    bad += ["rss"] if status == "FAIL" else []
    print(f"  {status}  peak RSS at 60 users {peak:.1f} MB  budget under 100 MB")
    print("RESULT: " + ("FAIL (" + ", ".join(bad) + ")" if bad else "PASS"))
    return 1 if bad else 0


def run(pid):
    admin = Client()
    admin.login("admin", PW)
    for k in SPACES:
        assert admin.req("POST", "/api/spaces", {"key": k, "name": k.title()})[0] in (200, 201)

    # Users: temporary passwords from the admin API, then a real password set by each user.
    users = []
    for u in range(N_USERS):
        name = f"user{u:02d}"
        s, js = admin.req("POST", "/api/admin/users", {"username": name, "display_name": f"User {u}"})
        assert s == 201, (s, js)
        c = Client()
        c.login(name, js["temporary_password"])
        s, js2 = c.req("POST", "/api/me/password", {"current_password": js["temporary_password"], "new_password": PW})
        assert s in (200, 204), (s, js2)
        for k in SPACES:
            role = "editor" if u % 3 else "viewer"
            if (u + SPACES.index(k)) % 4 != 3:  # each user sees about 3 of the 4 spaces
                assert admin.req("PUT", f"/api/spaces/{k}/members/{name}", {"role": role})[0] in (200, 204)
        users.append(name)

    # Seed pages: a tree of 50 top-level pages, the rest nested under them.
    t0 = time.time()
    ids = {k: [] for k in SPACES}

    def seed(k):
        c = Client()
        c.login("admin", PW)
        pages = CORPUS.get(k) or [(f"Page {i}", page_md(i)) for i in range(PER_SPACE)]
        for i, (title, md) in enumerate(pages):
            parent = ids[k][i % 50] if i >= 50 else None
            s, js = c.req("POST", f"/api/spaces/{k}/pages", {"title": title, "markdown": md, "parent_id": parent})
            assert s in (200, 201), (s, js)
            ids[k].append(js["id"] if "id" in js else js["page"]["id"])

    with ThreadPoolExecutor(len(SPACES)) as ex:
        list(ex.map(seed, SPACES))
    total = sum(len(v) for v in ids.values())
    db_mb = sum(os.path.getsize(os.path.join(DATA, f)) for f in os.listdir(DATA) if f.startswith("tributary")) / 1e6
    now_mb, peak_mb = rss(pid)
    print(f"seeded {total} pages, {N_USERS} users in {time.time() - t0:.0f}s ({total / (time.time() - t0):.0f} pages/s); "
          f"db {db_mb:.0f} MB; RSS {now_mb} MB now, {peak_mb} MB peak", flush=True)

    results_by_level = {}
    for level in LEVELS:
        stats, errors, saves, peak = {}, {}, {}, [0.0]

        jobs = [(n, users, ids) for n in range(level)]
        if ARGS.threads:
            with ThreadPoolExecutor(level) as ex:
                results = list(ex.map(worker, jobs))
        else:
            with multiprocessing.Pool(level) as pool:
                results = pool.map(worker, jobs, chunksize=1)
        for st, er, sv in results:
            for op, xs in st.items():
                stats.setdefault(op, []).extend(xs)
            for k, v in er.items():
                errors[k] = errors.get(k, 0) + v
            for k, v in sv.items():
                saves[k] = saves.get(k, 0) + v
        peak[0] = max(peak[0], rss(pid)[1])
        results_by_level[level] = (stats, errors, peak[0])
        n = sum(len(v) for v in stats.values())
        print(f"\n== {level} concurrent users, {SECS}s: {n} requests, {n / SECS:.0f} req/s, peak RSS {peak[0]:.1f} MB, errors {errors or 'none'}, save answers {saves}")
        for op, xs in sorted(stats.items()):
            print(f"  {op:10s} n={len(xs):6d}  p50 {pct(xs, .5):6.1f} ms  p95 {pct(xs, .95):6.1f} ms  p99 {pct(xs, .99):6.1f} ms  max {max(xs) * 1000:7.1f} ms")
    if ARGS.tickets:
        tickets_phase(pid)
    print(f"\nfinal RSS: {rss(pid)}")
    return results_by_level


if __name__ == "__main__":
    main()
