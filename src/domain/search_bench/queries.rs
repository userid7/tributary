//! Benchmark queries: (kind, what the person types, title of the page they expect first).

pub const QUERIES: &[(&str, &str, &str)] = &[
    // exact title
    ("exact title", "Deploy to staging", "Deploy to staging"),
    (
        "exact title",
        "Deploy to production",
        "Deploy to production",
    ),
    (
        "exact title",
        "Deployment checklist",
        "Deployment checklist",
    ),
    ("exact title", "Rollback procedure", "Rollback procedure"),
    ("exact title", "On-call handbook", "On-call handbook"),
    ("exact title", "Backup and restore", "Backup and restore"),
    ("exact title", "Feature flags", "Feature flags"),
    // title words
    ("title words", "staging deploy", "Deploy to staging"),
    ("title words", "production deploy", "Deploy to production"),
    (
        "title words",
        "certificate renewal",
        "Runbook: certificate renewal",
    ),
    (
        "title words",
        "database failover",
        "Incident review: 2026-07-02 database failover",
    ),
    (
        "title words",
        "branching strategy",
        "Git branching strategy",
    ),
    (
        "title words",
        "interview process",
        "Hiring: interview process",
    ),
    (
        "title words",
        "checkout outage",
        "Incident review: 2026-03-04 checkout outage",
    ),
    // heading words
    ("heading words", "canary rollout", "Deploy to production"),
    (
        "heading words",
        "token refresh",
        "Authentication service design",
    ),
    ("heading words", "zero downtime", "Database migration guide"),
    ("heading words", "flaky tests", "Testing strategy"),
    ("heading words", "smoke tests", "Deploy to staging"),
    (
        "heading words",
        "restore drill",
        "Backup verification schedule",
    ),
    // body words
    ("body words", "pgbouncer", "Postgres connection pooling"),
    (
        "body words",
        "logrotate",
        "Runbook: disk full on database host",
    ),
    ("body words", "certbot", "Runbook: certificate renewal"),
    ("body words", "kubeadm", "Kubernetes cluster upgrade"),
    (
        "body words",
        "hnsw index",
        "Embedding pipeline architecture",
    ),
    ("body words", "idempotency key", "API rate limiting"),
    // phrase
    ("phrase", "\"five whys\"", "Incident review template"),
    (
        "phrase",
        "\"rolling restart\"",
        "Runbook: restart ingestion workers",
    ),
    ("phrase", "\"token bucket\"", "API rate limiting"),
    (
        "phrase",
        "\"expand and contract\"",
        "Database migration guide",
    ),
    // partial last word while typing
    ("partial word", "deploy to stag", "Deploy to staging"),
    ("partial word", "rollb", "Rollback procedure"),
    (
        "partial word",
        "onboard",
        "Onboarding checklist for new engineers",
    ),
    ("partial word", "kubern", "Kubernetes cluster upgrade"),
    (
        "partial word",
        "postgres conn",
        "Postgres connection pooling",
    ),
    (
        "partial word",
        "incident review temp",
        "Incident review template",
    ),
    // wrong case
    ("wrong case", "DEPLOY TO STAGING", "Deploy to staging"),
    ("wrong case", "rollback PROCEDURE", "Rollback procedure"),
    ("wrong case", "On-Call HandBook", "On-call handbook"),
    (
        "wrong case",
        "KUBERNETES cluster Upgrade",
        "Kubernetes cluster upgrade",
    ),
    // accents
    ("accents", "cafe", "Office café and catering"),
    ("accents", "resume screening", "Résumé screening guide"),
    ("accents", "naive bayes", "Naïve Bayes triage classifier"),
    ("accents", "café catering", "Office café and catering"),
    // typos
    ("typos", "deploymnet checklist", "Deployment checklist"),
    ("typos", "rolback procedure", "Rollback procedure"),
    (
        "typos",
        "databse migration guide",
        "Database migration guide",
    ),
    ("typos", "kuberentes upgrade", "Kubernetes cluster upgrade"),
    (
        "typos",
        "certifcate renewal",
        "Runbook: certificate renewal",
    ),
    ("typos", "monitring alerting", "Monitoring and alerting"),
    // Indonesian
    ("indonesian", "cuti dan izin", "Kebijakan cuti dan izin"),
    (
        "indonesian",
        "pemulihan basis data",
        "Prosedur pemulihan basis data",
    ),
    (
        "indonesian",
        "hari pertama karyawan",
        "Panduan hari pertama karyawan baru",
    ),
    (
        "indonesian",
        "klaim penggantian biaya",
        "Klaim penggantian biaya",
    ),
    (
        "indonesian",
        "rapat perencanaan kuartal",
        "Catatan rapat perencanaan kuartal 4",
    ),
    ("indonesian", "panduan on-call", "Panduan on-call mingguan"),
    ("indonesian", "kerja remote", "Kebijakan kerja jarak jauh"),
    // English, natural questions and everyday wording
    ("english", "how to deploy to staging", "Deploy to staging"),
    ("english", "who is on call this week", "On-call handbook"),
    (
        "english",
        "what to do when the disk is full",
        "Runbook: disk full on database host",
    ),
    ("english", "set up my laptop", "Local development setup"),
    ("english", "request time off", "Time off and leave policy"),
    (
        "english",
        "how do I get my money back for travel",
        "Expense reimbursement",
    ),
    // single words with similar pages competing (ranking among similar titles)
    ("similar titles", "rollback", "Rollback procedure"),
    ("similar titles", "backup", "Backup and restore"),
    (
        "similar titles",
        "onboarding buddy",
        "Onboarding buddy guide",
    ),
    (
        "similar titles",
        "deploy previews",
        "Deploy previews for pull requests",
    ),
    (
        "similar titles",
        "onboarding checklist",
        "Onboarding checklist for new engineers",
    ),
    (
        "similar titles",
        "incident review template",
        "Incident review template",
    ),
    // word forms and synonyms (no stemming, no synonym list today)
    ("word forms", "deploying to staging", "Deploy to staging"),
    ("word forms", "backups", "Backup and restore"),
    ("word forms", "rotating secrets", "Secrets rotation"),
    ("word forms", "alerts monitoring", "Monitoring and alerting"),
    ("word forms", "oncall", "On-call handbook"),
    ("word forms", "postmortem", "Incident review template"),
    ("word forms", "k8s upgrade", "Kubernetes cluster upgrade"),
    // more body words, with common words around them
    (
        "body words",
        "circuit breaker",
        "Incident review: 2026-03-04 checkout outage",
    ),
    (
        "body words",
        "dead sockets",
        "Incident review: 2026-07-02 database failover",
    ),
    (
        "body words",
        "two reviewers approve release",
        "Deploy to production",
    ),
    (
        "body words",
        "kubectl scale replicas",
        "Runbook: high CPU on api nodes",
    ),
    (
        "body words",
        "izin sakit surat dokter",
        "Kebijakan cuti dan izin",
    ),
];
