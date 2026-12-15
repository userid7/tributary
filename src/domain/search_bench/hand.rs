//! Hand-written core of the benchmark corpus: (space, title, markdown).
//! Rare words that queries target (pgbouncer, logrotate, certbot, kubeadm, hnsw, idempotency)
//! appear in exactly one page here and nowhere in the generated filler.

pub const HAND: &[(&str, &str, &str)] = &[
    (
        "eng",
        "Deploy to staging",
        r#"# Deploy to staging

Staging is the shared pre-production environment. Every merge to `main` can be deployed here before it goes to [[Deploy to production]].

## Prerequisites

- VPN connected and `kubectl` pointing at the staging cluster
- Your branch is green in CI
- No one else holds the staging lock in #deploys

## Steps

```bash
./scripts/deploy.sh staging --ref my-branch
./scripts/wait-ready.sh staging
```

## Smoke tests

Run `make smoke ENV=staging`. It logs in, creates a page, searches for it and checks the health endpoint. If anything fails, post the output in #deploys and do not promote the build.

See also the [[Deployment checklist]].
"#,
    ),
    (
        "eng",
        "Deploy to production",
        r#"# Deploy to production

Production deploys happen on weekdays before 16:00 local time. Never deploy during a [[Deployment freeze policy]] window.

## Approval

Two reviewers must approve the release pull request. The release manager posts the plan in #deploys.

## Canary rollout

Send 5% of traffic to the new build for ten minutes. Watch error rate and p95 latency on the main dashboard. Promote to 50% and then 100% only if both stay flat.

```bash
./scripts/deploy.sh production --canary 5
./scripts/promote.sh production --to 100
```

## Rollback

If the canary misbehaves, follow the [[Rollback procedure]]. Do not try to fix forward during an incident.
"#,
    ),
    (
        "eng",
        "Deployment checklist",
        r#"# Deployment checklist

Use this list for every release, big or small.

- [ ] Release notes drafted
- [ ] Database migrations reviewed and backward compatible
- [ ] Feature flags default to off
- [ ] Dashboards open: errors, latency, queue depth
- [ ] On-call engineer told about the release
- [ ] Rollback plan written down

When all boxes are ticked, continue with [[Deploy to staging]].
"#,
    ),
    (
        "eng",
        "Deployment freeze policy",
        r#"# Deployment freeze policy

We freeze production deploys during the last week of each quarter, public holidays and the days around big customer launches.

Emergency fixes still go out, but the CTO must approve them. The freeze calendar lives in the shared calendar named "Freeze".
"#,
    ),
    (
        "eng",
        "Rollback procedure",
        r#"# Rollback procedure

Rolling back is always allowed and never needs approval.

1. Announce the rollback in #incidents.
2. Run `./scripts/rollback.sh production` to restore the previous release.
3. Check that error rate returns to normal.
4. If a migration ran, check the [[Database migration guide]] before reverting the schema.

Write a short [[Incident review template]] entry afterwards, even for small rollbacks.
"#,
    ),
    (
        "eng",
        "Architecture overview",
        r#"# Architecture overview

The platform has four parts: the web app, the API, the worker fleet and the data stores.

## API

A stateless service behind a load balancer. It talks to Postgres through [[Postgres connection pooling]] and publishes jobs to the message broker, see [[ADR 007 message broker choice]].

## Workers

Workers consume jobs for embedding, summarising and sending email. Each worker type scales on queue depth. See [[Embedding pipeline architecture]].

## Data stores

Postgres for relational data, object storage for uploads, a vector index for semantic search.

## Authentication

Handled by a separate service, see [[Authentication service design]].
"#,
    ),
    (
        "eng",
        "Authentication service design",
        r#"# Authentication service design

The auth service issues short-lived access tokens and long-lived refresh tokens.

## Token lifetime

Access tokens live for 15 minutes. Refresh tokens live for 30 days and rotate on every use.

## Token refresh

The client calls `/auth/refresh` with the refresh token. The server marks the old token used and returns a new pair. Reuse of a used token revokes the whole session family.

## Single sign-on

SAML and OIDC providers are configured per customer in the admin console.
"#,
    ),
    (
        "eng",
        "Database migration guide",
        r#"# Database migration guide

Schema changes must never break the running release.

## Zero downtime migrations

Use the expand and contract pattern: add the new column, deploy code that writes both, backfill, switch reads, then drop the old column in a later release.

## Locks

Avoid statements that take long exclusive locks. Create indexes with `CREATE INDEX CONCURRENTLY`.

## Review

Every migration needs a reviewer from the data team. Test it against a copy of production data first.
"#,
    ),
    (
        "eng",
        "Postgres connection pooling",
        r#"# Postgres connection pooling

Each API pod opens at most 10 connections. In front of the database we run pgbouncer in transaction mode.

## Settings

- `default_pool_size = 40`
- `max_client_conn = 800`
- `server_idle_timeout = 600`

Session level features such as advisory locks and prepared statements by name do not work through the pool. Use the direct connection for migrations.
"#,
    ),
    (
        "eng",
        "API rate limiting",
        r#"# API rate limiting

Public endpoints use a token bucket per API key: 60 requests per minute with bursts of 20.

Clients that exceed the limit get HTTP 429 with a `Retry-After` header. Write endpoints accept an idempotency key so retries are safe.
"#,
    ),
    (
        "eng",
        "Code review guidelines",
        r#"# Code review guidelines

Reviews are about shared ownership, not gatekeeping.

- Answer review requests within one working day
- Small pull requests, under 400 changed lines
- Separate refactors from behaviour changes
- Prefix nitpicks with `nit:`

Authors merge their own pull requests after approval. See [[Git branching strategy]].
"#,
    ),
    (
        "eng",
        "Git branching strategy",
        r#"# Git branching strategy

We use trunk-based development. Short-lived branches are cut from `main` and merged within two days. Releases are tagged on `main`; there is no long-lived develop branch.

Hotfixes branch from the release tag and are merged back into `main` the same day.
"#,
    ),
    (
        "eng",
        "Local development setup",
        r#"# Local development setup

Set up your laptop in about thirty minutes.

1. Install Docker, Rust and Node 22.
2. Clone the monorepo and run `make bootstrap`.
3. Copy `.env.example` to `.env` and ask in #dev-help for the sandbox keys.
4. Run `make dev` and open http://localhost:3000.

Stuck? The onboarding buddy from the [[Onboarding checklist for new engineers]] can help.
"#,
    ),
    (
        "eng",
        "Testing strategy",
        r#"# Testing strategy

We follow a test pyramid: many unit tests, fewer integration tests, a handful of end to end flows.

## Flaky tests

A test that fails once in a hundred runs is a bug. Quarantine it within a day using the `@flaky` tag and open a ticket. Quarantined tests are reviewed every Friday.

## Test data

Use factories, never copies of production data.
"#,
    ),
    (
        "eng",
        "LLM prompt evaluation harness",
        r#"# LLM prompt evaluation harness

Every prompt change is scored against a fixed set of examples before it ships.

## How it works

The harness replays 300 saved conversations, calls the candidate prompt and compares answers with a grader model. Scores are stored per prompt version.

## Regression gate

A prompt change that drops the overall score by more than 2 points does not merge. Write the failing cases into the review.
"#,
    ),
    (
        "eng",
        "Embedding pipeline architecture",
        r#"# Embedding pipeline architecture

Documents are chunked, embedded and written to a vector index so the assistant can retrieve them.

## Index

We use an HNSW index with `m = 16` and `ef_construction = 200`. Queries over-fetch 50 candidates and a reranker keeps the best 8.

## Backpressure

The embedding queue is bounded. When it passes 10,000 jobs the API slows ingestion. See the [[Incident review: 2026-05-19 embedding queue backlog]].
"#,
    ),
    (
        "eng",
        "Model serving latency budget",
        r#"# Model serving latency budget

Chat answers must start streaming in under 800 ms at p95.

| Step | Budget |
|---|---|
| Auth and routing | 40 ms |
| Retrieval | 150 ms |
| Prompt build | 30 ms |
| First token from model | 500 ms |

Measure with the tracing dashboard, not with local timers.
"#,
    ),
    (
        "eng",
        "Incident review: 2026-03-04 checkout outage",
        r#"# Incident review: 2026-03-04 checkout outage

Customers could not pay for 47 minutes.

## Timeline

- 09:12 deploy of release 2.3
- 09:20 payment errors rise
- 09:59 rollback complete

## Root cause

A new payment provider timeout of 30 seconds exhausted the web worker pool.

## Action items

- Lower the provider timeout to 3 seconds
- Add a circuit breaker
- Alert on worker pool saturation
"#,
    ),
    (
        "eng",
        "Incident review: 2026-05-19 embedding queue backlog",
        r#"# Incident review: 2026-05-19 embedding queue backlog

New documents were searchable only after three hours.

## Timeline

- 13:00 a customer imported 40,000 files
- 13:40 queue depth alert ignored as noise
- 16:05 workers scaled out

## Root cause

Autoscaling used CPU, but embedding jobs wait on the model API, so CPU stayed low.

## Action items

- Scale workers on queue depth
- Add per-customer import limits
"#,
    ),
    (
        "eng",
        "Incident review: 2026-07-02 database failover",
        r#"# Incident review: 2026-07-02 database failover

The primary Postgres node failed and the replica was promoted after 6 minutes.

## Timeline

- 02:14 primary unreachable
- 02:20 replica promoted
- 02:41 all services reconnected

## Root cause

A cloud host maintenance event. Connections did not recover because pool settings kept dead sockets.

## Action items

- Enable keepalive in the pool
- Practise failover every quarter, see [[Disaster recovery plan]]
"#,
    ),
    (
        "eng",
        "Incident review template",
        r#"# Incident review template

Copy this page for each incident. Reviews are blameless: we look for gaps in the system, not people.

## Summary
## Impact
## Timeline
## Root cause
## What went well
## Action items

Use the five whys to dig past the first obvious cause. Share the review in #incidents within five working days.
"#,
    ),
    (
        "eng",
        "Feature flags",
        r#"# Feature flags

Flags let us ship code dark and release it to customers gradually.

- Flags are named `area.feature`, for example `search.reranking`
- Every flag has an owner and an expiry date
- Remove a flag within two weeks of full rollout

Flags default to off in new environments.
"#,
    ),
    (
        "eng",
        "Logging conventions",
        r#"# Logging conventions

Log as JSON, one event per line, with `level`, `msg`, `request_id` and `user_id` fields.

Never log passwords, tokens or full request bodies. Use `warn` for things that need a human within a day and `error` only for things that page someone.
"#,
    ),
    (
        "eng",
        "Dependency upgrade process",
        r#"# Dependency upgrade process

A bot opens a pull request every Monday with minor upgrades. Merge them if CI is green. Major upgrades get a ticket and an owner.

Security advisories rated high or critical are upgraded within 48 hours.
"#,
    ),
    (
        "eng",
        "ADR 007 message broker choice",
        r#"# ADR 007: message broker choice

**Status:** accepted

We chose Kafka over RabbitMQ because replaying events is needed for rebuilding the search index and the embedding store.

## Consequences

Operations must run a three node cluster. Consumers must be idempotent. See [[Architecture overview]].
"#,
    ),
    (
        "eng",
        "Naïve Bayes triage classifier",
        r#"# Naïve Bayes triage classifier

A tiny model that routes new support tickets to the right team. It trains in seconds from the last 90 days of labelled tickets and beats the keyword rules by 12 points of accuracy.

Retrain it weekly with `make triage-train`.
"#,
    ),
    (
        "eng",
        "Bug triage process",
        r#"# Bug triage process

Every Tuesday the on-call engineer and a product manager sort new bugs.

- P0: customer cannot work, fix today
- P1: workaround exists, fix this sprint
- P2: annoying, schedule when convenient
"#,
    ),
    (
        "eng",
        "Release notes v2.4",
        r#"# Release notes v2.4

## New

- Saved searches
- Faster page loads

## Fixed

- Export to PDF cut off wide tables
- Dark mode flicker on first load
"#,
    ),
    (
        "ops",
        "On-call handbook",
        r#"# On-call handbook

One engineer is primary on-call for a week, another is secondary. The rota is in the paging tool.

## Handover

Hand over on Monday at 10:00 with a short note: open incidents, risky deploys, noisy alerts.

## When paged

Acknowledge within 5 minutes. If you cannot solve it in 15 minutes, page the secondary. For customer-visible outages start an incident channel and follow the [[Incident review template]].

## Compensation

On-call weeks give two days of time off in lieu.
"#,
    ),
    (
        "ops",
        "Runbook: high CPU on api nodes",
        r#"# Runbook: high CPU on api nodes

## Symptoms

Alert `api-cpu-high` fires when CPU stays above 85% for ten minutes.

## Steps

1. Check the traffic graph for a spike.
2. Run `kubectl top pods -n api`.
3. Scale out: `kubectl scale deploy/api --replicas=12`.
4. If one pod is hot, delete it and let it restart.
"#,
    ),
    (
        "ops",
        "Runbook: disk full on database host",
        r#"# Runbook: disk full on database host

## Symptoms

Alert `db-disk-90` fires or writes start failing.

## Steps

1. Find large files with `du -sh /var/lib/postgresql/*`.
2. Force a logrotate run: `logrotate -f /etc/logrotate.conf`.
3. Remove old WAL archives only after checking the replica has them.
4. Extend the volume if usage stays above 80%.
"#,
    ),
    (
        "ops",
        "Runbook: certificate renewal",
        r#"# Runbook: certificate renewal

Certificates renew automatically with certbot thirty days before expiry.

## When renewal fails

1. Run `certbot renew --dry-run` and read the error.
2. Check that port 80 reaches the host.
3. Reload the proxy after a manual renewal.

Alert `cert-expiry-14d` means automation has failed.
"#,
    ),
    (
        "ops",
        "Runbook: restart ingestion workers",
        r#"# Runbook: restart ingestion workers

Use a rolling restart so no jobs are lost.

```bash
kubectl rollout restart deploy/ingest-worker
kubectl rollout status deploy/ingest-worker
```

Never delete all pods at once: running jobs would be requeued and processed twice.
"#,
    ),
    (
        "ops",
        "Backup and restore",
        r#"# Backup and restore

## Backups

The database is backed up nightly at 01:00 and write-ahead logs stream continuously. Object storage keeps versions for 30 days.

## Restore

To restore, create a new instance from the latest snapshot, replay logs to the target time and point a staging copy at it first. See [[Backup verification schedule]].
"#,
    ),
    (
        "ops",
        "Backup verification schedule",
        r#"# Backup verification schedule

A backup nobody has restored is only a hope.

## Restore drill

Every month an engineer restores last night's backup to a scratch instance and runs the data checks. Results go in the ops log.

## Quarterly

Once per quarter we restore into a full staging environment.
"#,
    ),
    (
        "ops",
        "Monitoring and alerting",
        r#"# Monitoring and alerting

Dashboards show the four golden signals: latency, traffic, errors and saturation.

Alerts must be actionable. If an alert is ignored twice, fix it or delete it. Every alert links to a runbook, for example [[Runbook: high CPU on api nodes]].
"#,
    ),
    (
        "ops",
        "Alert: p95 latency high",
        r#"# Alert: p95 latency high

Fires when API p95 latency is above 400 ms for 5 minutes.

Check recent deploys first, then database slow queries, then the model provider status page.
"#,
    ),
    (
        "ops",
        "Kubernetes cluster upgrade",
        r#"# Kubernetes cluster upgrade

We upgrade one minor version per quarter.

1. Read the release notes for removed APIs.
2. Upgrade the control plane with kubeadm upgrade apply.
3. Drain and upgrade worker nodes one at a time.
4. Run the smoke tests from [[Deploy to staging]].
"#,
    ),
    (
        "ops",
        "Secrets rotation",
        r#"# Secrets rotation

Rotate database credentials every 90 days and API keys every 180 days. Secrets live in the vault, never in git.

After rotation restart the services that read them at start up.
"#,
    ),
    (
        "ops",
        "Disaster recovery plan",
        r#"# Disaster recovery plan

Targets: recovery point 5 minutes, recovery time 2 hours.

If a whole region is lost, restore from cross-region snapshots, switch DNS and tell customers on the status page. Practise failover every quarter.
"#,
    ),
    (
        "ops",
        "Cloud cost review",
        r#"# Cloud cost review

Spend review is the first Thursday of the month. The biggest items are GPU inference, object storage and egress.

Tag every resource with `team` and `service`, or finance cannot split the bill.
"#,
    ),
    (
        "ops",
        "Prosedur pemulihan basis data",
        r#"# Prosedur pemulihan basis data

Gunakan prosedur ini bila basis data utama rusak atau data terhapus tidak sengaja.

## Langkah

1. Hentikan penulisan dari aplikasi.
2. Pilih cadangan terakhir yang sehat.
3. Pulihkan ke server baru dan periksa jumlah baris tabel utama.
4. Arahkan aplikasi ke server baru setelah diperiksa oleh dua orang.

Lihat juga [[Backup and restore]].
"#,
    ),
    (
        "ops",
        "Panduan on-call mingguan",
        r#"# Panduan on-call mingguan

Setiap minggu satu engineer berjaga sebagai on-call utama. Jawab panggilan dalam lima menit. Bila tidak bisa menyelesaikan dalam lima belas menit, hubungi engineer cadangan.

Catat semua kejadian di kanal insiden agar tim berikutnya tahu konteksnya.
"#,
    ),
    (
        "ops",
        "Catatan rapat operasional mingguan",
        r#"# Catatan rapat operasional mingguan

## Agenda

- Tinjauan alert minggu lalu
- Rencana pemeliharaan server
- Biaya cloud bulan ini

## Keputusan

Pemeliharaan basis data dijadwalkan Sabtu malam. Alert yang berisik akan dihapus.
"#,
    ),
    (
        "hand",
        "Welcome to the wiki",
        r#"# Welcome to the wiki

This is the home of everything we know. Start with the [[Onboarding checklist for new engineers]] or the [[Remote work policy]].

Write pages for your future self. If you find something wrong, fix it.
"#,
    ),
    (
        "hand",
        "Onboarding checklist for new engineers",
        r#"# Onboarding checklist for new engineers

## First day

- Laptop, accounts and the security training
- Meet your onboarding buddy
- Follow [[Local development setup]]

## First week

Ship a small change to production with your buddy. Read the [[Code review guidelines]].

## First month

Shadow one on-call week, see the [[On-call handbook]].
"#,
    ),
    (
        "hand",
        "Panduan hari pertama karyawan baru",
        r#"# Panduan hari pertama karyawan baru

Selamat datang! Pada hari pertama Anda akan menerima laptop, akun email dan akses ke wiki ini.

## Jadwal

- 09:00 perkenalan dengan tim
- 10:30 pelatihan keamanan
- 13:00 makan siang bersama

Tanyakan apa saja kepada rekan pendamping Anda.
"#,
    ),
    (
        "hand",
        "Kebijakan cuti dan izin",
        r#"# Kebijakan cuti dan izin

Setiap karyawan tetap berhak atas 12 hari cuti tahunan. Ajukan cuti minimal tujuh hari sebelumnya melalui sistem HR.

## Izin sakit

Izin sakit lebih dari dua hari memerlukan surat dokter.

## Cuti melahirkan

Tiga bulan, sesuai peraturan pemerintah.
"#,
    ),
    (
        "hand",
        "Klaim penggantian biaya",
        r#"# Klaim penggantian biaya

Simpan struk untuk semua biaya perjalanan dinas dan pembelian kantor. Kirim klaim sebelum tanggal 25 setiap bulan melalui formulir keuangan.

Klaim di atas satu juta rupiah perlu persetujuan atasan.
"#,
    ),
    (
        "hand",
        "Kebijakan kerja jarak jauh",
        r#"# Kebijakan kerja jarak jauh

Tim boleh bekerja remote dua hari dalam seminggu. Hari tatap muka ditentukan oleh tim masing-masing.

Pastikan Anda dapat dihubungi pada jam kerja inti, 10:00 sampai 15:00.
"#,
    ),
    (
        "hand",
        "Remote work policy",
        r#"# Remote work policy

Work from anywhere in the country for up to four weeks a year. Core hours are 10:00 to 15:00 Jakarta time. Inform your manager before travelling and keep the company laptop updated.
"#,
    ),
    (
        "hand",
        "Time off and leave policy",
        r#"# Time off and leave policy

Full time staff get 12 days of annual leave plus public holidays. Request leave at least a week ahead in the HR system. Sick leave beyond two days needs a doctor's note.
"#,
    ),
    (
        "hand",
        "Expense reimbursement",
        r#"# Expense reimbursement

Keep receipts for travel and office purchases. Submit claims by the 25th. Amounts above one million rupiah need manager approval.
"#,
    ),
    (
        "hand",
        "Office café and catering",
        r#"# Office café and catering

The ground floor café is open from 08:00 to 16:00. Team lunches can be ordered through the catering form two days ahead. Dietary needs go in the notes field.
"#,
    ),
    (
        "hand",
        "Résumé screening guide",
        r#"# Résumé screening guide

Look for evidence of shipped work, not keywords. Two people read every résumé independently and compare notes before the first call.

Next step: [[Hiring: interview process]].
"#,
    ),
    (
        "hand",
        "Hiring: interview process",
        r#"# Hiring: interview process

1. Recruiter call, 20 minutes
2. Technical conversation, 60 minutes
3. Take-home or pairing session
4. Values interview with the team

Decisions are made within three working days of the last interview.
"#,
    ),
    (
        "hand",
        "Password and 2FA guide",
        r#"# Password and 2FA guide

Use the company password manager. Turn on two-factor authentication with an authenticator app or a hardware key for email, the code host and the cloud console.

Report a lost phone or key to security immediately.
"#,
    ),
    (
        "hand",
        "Performance review cycle",
        r#"# Performance review cycle

Reviews happen twice a year, in June and December. Write a self review, collect feedback from three peers and meet your manager for a calibration conversation.
"#,
    ),
    (
        "hand",
        "Customer support escalation",
        r#"# Customer support escalation

Support tier 1 answers within one hour. Tier 2 engineers join for bugs. Anything affecting several customers is escalated to the on-call engineer and a status page note is posted.
"#,
    ),
    (
        "hand",
        "Frequently asked questions",
        r#"# Frequently asked questions

**Where do I find the office wifi password?** On the pinned note in #general.

**Who approves my laptop upgrade?** Your manager.

**How do I book a meeting room?** Use the calendar.
"#,
    ),
    (
        "hand",
        "Tech talks",
        r#"# Tech talks

Every second Friday someone presents for 30 minutes on anything technical. Recordings are kept for six months. Sign up on the shared sheet.
"#,
    ),
    (
        "hand",
        "Meeting notes: Q3 planning 2026-07-08",
        r#"# Meeting notes: Q3 planning 2026-07-08

## Attendees

Product, engineering and design leads.

## Decisions

- Search quality is the top priority
- Saved searches ship in v2.4
- Hiring two more engineers
"#,
    ),
    (
        "hand",
        "Meeting notes: weekly engineering sync 2026-11-24",
        r#"# Meeting notes: weekly engineering sync 2026-11-24

## Updates

- Embedding pipeline is stable after the queue limits
- Staging is flaky on Mondays, investigating

## Actions

- Ask finance about GPU budget
- Plan the December deploy freeze
"#,
    ),
    (
        "hand",
        "Catatan rapat perencanaan kuartal 4",
        r#"# Catatan rapat perencanaan kuartal 4

## Peserta

Pimpinan produk, engineering dan penjualan.

## Keputusan

- Fokus pada kualitas pencarian dan kecepatan
- Dua klien baru di Surabaya akan diaktifkan bulan Oktober
- Anggaran pelatihan dinaikkan
"#,
    ),
    (
        "eng",
        "Mobile app release rollback",
        r#"# Mobile app release rollback

App store releases cannot be rolled back instantly. Halt the staged rollout in the store console, then ship a fixed build. Use the remote kill switch for broken features. Compare with the web [[Rollback procedure]].
"#,
    ),
    (
        "eng",
        "Staging environment",
        r#"# Staging environment

Staging mirrors production at a tenth of the size. Data is refreshed from anonymised production snapshots every Sunday. To put a build there, see [[Deploy to staging]]. Staging is not for load tests.
"#,
    ),
    (
        "eng",
        "Production access requests",
        r#"# Production access requests

Engineers get read-only production access after their first month. Write access is granted for one hour at a time through the access tool and every session is recorded. Rollback and deploy rights are separate roles.
"#,
    ),
    (
        "eng",
        "Deploy previews for pull requests",
        r#"# Deploy previews for pull requests

Every pull request gets a temporary preview environment at `pr-123.preview.example.test`. It is deleted when the pull request closes. Previews use a tiny shared database and fake payment keys.
"#,
    ),
    (
        "eng",
        "Deployment metrics dashboard",
        r#"# Deployment metrics dashboard

Tracks deploy frequency, lead time, change failure rate and time to restore. Review it in the monthly engineering sync. Staging and production deploys are counted separately.
"#,
    ),
    (
        "ops",
        "Backup retention costs",
        r#"# Backup retention costs

Keeping 30 days of snapshots costs about 4% of our storage bill. Moving older backups to cold storage would save money but slows a restore to several hours. Finance reviews this yearly.
"#,
    ),
    (
        "hand",
        "Onboarding buddy guide",
        r#"# Onboarding buddy guide

A buddy is the friendly first contact for a new colleague for their first three months. Meet twice a week at first. Introduce them around, explain the team habits and answer the small questions. The main list is in the [[Onboarding checklist for new engineers]].
"#,
    ),
];
