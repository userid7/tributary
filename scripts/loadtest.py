"""Tributary load test: seed many pages and users, then hit the server with concurrent users.

Usage: python scripts/loadtest.py <trib binary> <empty data dir> [pages_per_space=2500] [levels=10,30,60] [seconds=30]
The data dir is deleted and recreated. Each simulated user sends requests back to back with no pause:
65% page views, 10% tree, 12% search, 5% recent changes, 8% edit and save. Windows only for RSS (PowerShell).

Realistic corpus (optional): set LOADTEST_CORPUS to a JSON lines file of {space, title, markdown} made by the
search benchmark (`TRIB_BENCH_EXPORT=corpus.jsonl cargo test export_corpus`). Its spaces and pages replace the
generated ones (pages_per_space is ignored) and the search step uses the benchmark's queries from corpus.jsonl.queries.json.
"""
import http.client, json, os, random, shutil, subprocess, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
from urllib.parse import quote

BIN, DATA = sys.argv[1], sys.argv[2]
PER_SPACE = int(sys.argv[3]) if len(sys.argv) > 3 else 2500
LEVELS = [int(x) for x in (sys.argv[4] if len(sys.argv) > 4 else "10,30,60").split(",")]
SECS = int(sys.argv[5]) if len(sys.argv) > 5 else 30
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

    def req(self, method, path, body=None):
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
            js = json.loads(raw) if raw else None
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
    out = subprocess.run(["powershell", "-NoProfile", "-Command",
                          f"$p=Get-Process -Id {pid}; '{{0:N1}} {{1:N1}}' -f ($p.WorkingSet64/1MB), ($p.PeakWorkingSet64/1MB)"],
                         capture_output=True, text=True).stdout.split()
    return float(out[0].replace(",", "")), float(out[1].replace(",", ""))


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(len(xs) * p))] * 1000 if xs else 0


def main():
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
        run(srv.pid)
    finally:
        srv.terminate()
        srv.wait()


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

    for level in LEVELS:
        stats, errors, saves, peak = {}, {}, {}, [0.0]
        lock = threading.Lock()
        stop = time.time() + SECS

        def worker(n):
            name = users[n % N_USERS]
            c = Client()
            c.login(name, PW)
            rnd = random.Random(n)
            mine = [k for k in SPACES if (n % N_USERS + SPACES.index(k)) % 4 != 3]
            while time.time() < stop:
                k = rnd.choice(mine)
                pid_ = rnd.choice(ids[k])
                r = rnd.random()
                if r < 0.65:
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
                    s, _ = c.req(*calls[0])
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
                        with lock:
                            saves[s] = saves.get(s, 0) + 1
                dt = time.perf_counter() - t
                with lock:
                    stats.setdefault(op, []).append(dt)
                    if not ok:
                        errors[(op, s)] = errors.get((op, s), 0) + 1

        def sampler():
            while time.time() < stop:
                peak[0] = max(peak[0], rss(pid)[0])
                time.sleep(2)

        threading.Thread(target=sampler, daemon=True).start()
        with ThreadPoolExecutor(level) as ex:
            list(ex.map(worker, range(level)))
        n = sum(len(v) for v in stats.values())
        print(f"\n== {level} concurrent users, {SECS}s: {n} requests, {n / SECS:.0f} req/s, peak RSS {peak[0]:.1f} MB, errors {errors or 'none'}, save answers {saves}")
        for op, xs in sorted(stats.items()):
            print(f"  {op:10s} n={len(xs):6d}  p50 {pct(xs, .5):6.1f} ms  p95 {pct(xs, .95):6.1f} ms  p99 {pct(xs, .99):6.1f} ms  max {max(xs) * 1000:7.1f} ms")
    print(f"\nfinal RSS: {rss(pid)}")


main()
